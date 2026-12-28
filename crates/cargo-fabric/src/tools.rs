//! Private, content-pinned tool cache. No process-global JAVA_HOME or PATH edits.
mod cache;
mod dependencies;
mod gradle;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod jdk;
mod provided;
pub(crate) mod staging;

pub use cache::CacheAction;
pub(crate) use dependencies::checked_manifest;
pub(crate) use provided::Provided;

use crate::file_lock::FileLock;
use anyhow::{Context, Result, bail, ensure};
use data_encoding::HEXLOWER;
use directories::ProjectDirs;
use flate2::read::GzDecoder;
use lzma_rust2::XzReader;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    env,
    fs::{self, File},
    io::{self, BufReader, Read},
    path::{Path, PathBuf},
    process::{ChildStdout, Command, ExitStatus, Stdio},
    time::Duration,
};
use tempfile::NamedTempFile;
use zip::ZipArchive;

#[derive(Clone, Deserialize)]
struct Download(String, String);
#[derive(Deserialize)]
struct Manifest {
    jdk: BTreeMap<String, Download>,
    gradle: Download,
    windows: Download,
    linux: Vec<Download>,
    fabric_bundle: Download,
    mixin: Vec<Download>,
    vulkan: Vec<Download>,
    play: Vec<Download>,
    classpath: Vec<Download>,
    provided: BTreeMap<String, Vec<Download>>,
}

impl Manifest {
    fn java_dependencies(&self) -> impl Iterator<Item = &Download> {
        self.classpath
            .iter()
            .chain(&self.mixin)
            .chain(&self.vulkan)
            .chain(&self.play)
            .chain(self.provided.values().flatten())
    }
}

pub fn platform() -> String {
    format!("{}-{}", env::consts::OS, env::consts::ARCH)
}

pub(crate) fn file_hash(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut sha = Sha256::new();
    let mut buf = [0; 65536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        sha.update(&buf[..n]);
    }
    Ok(HEXLOWER.encode(&sha.finalize()))
}

pub struct Tools {
    pub root: PathBuf,
    manifest: Manifest,
    pub offline: bool,
}

impl Tools {
    pub fn new(offline: bool) -> Result<Self> {
        let root = env::var_os("RUST_FABRIC_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                ProjectDirs::from("dev", "RustFabric", "rust-fabric")
                    .map(|p| p.cache_dir().to_owned())
            })
            .context("set RUST_FABRIC_HOME to a cache directory")?;
        fs::create_dir_all(&root)?;
        Self::in_directory(&root, offline)
    }

    pub(crate) fn in_directory(root: &Path, offline: bool) -> Result<Self> {
        Ok(Self {
            root: root.canonicalize()?,
            manifest: serde_json::from_str(include_str!("../../../versions/26.4.1-tools.json"))?,
            offline,
        })
    }

    fn download(&self, Download(url, sha): &Download) -> Result<PathBuf> {
        let downloads = self.root.join("downloads");
        staging::directory(&downloads)?;
        let dir = downloads.join(sha);
        staging::directory(&dir)?;
        let dest = dir.join(url.rsplit('/').next().unwrap());
        // Readers can verify an immutable, atomically published file in
        // parallel. A miss waits for any publisher and checks again.
        let verified = || -> Result<bool> {
            match dest.symlink_metadata() {
                Ok(m) => Ok(m.is_file() && file_hash(&dest)? == *sha),
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
                Err(e) => Err(e.into()),
            }
        };
        if staging::published(verified())? {
            return Ok(dest);
        }
        let _download = FileLock::acquire(&dir.join("download.lock"))?;
        if verified()? {
            return Ok(dest);
        }
        // Recover interrupted work even when offline mode prevents a retry.
        let entry = staging::Entry::acquire(&self.root, sha)?;
        ensure!(
            !self.offline,
            "missing verified cache entry for {url}, run once without --offline"
        );
        eprintln!("Fetching {url}");
        let stage = entry.stage()?;
        let mut tmp = NamedTempFile::new_in(stage.path())?;
        let mut response = ureq::get(url)
            .config()
            .timeout_global(Some(Duration::from_secs(600)))
            .build()
            .call()
            .with_context(|| format!("downloading {url}"))?;
        io::copy(
            &mut response.body_mut().as_reader().take(512 * 1024 * 1024),
            &mut tmp,
        )?;
        ensure!(file_hash(tmp.path())? == *sha, "SHA-256 mismatch for {url}");
        tmp.persist(&dest)?;
        Ok(dest)
    }

    fn install_checked(
        &self,
        name: &str,
        download: &Download,
        validate: impl Fn(&Path) -> Result<bool>,
    ) -> Result<PathBuf> {
        let slot = format!("{name}-{}", &download.1[..16]);
        let extract = |unpack: &Path| {
            let archive = File::open(self.download(download)?)?;
            if download.0.ends_with(".zip") {
                ZipArchive::new(archive)?.extract(unpack)?;
            } else {
                tar::Archive::new(GzDecoder::new(archive)).unpack(unpack)?;
            }
            staging::single_root(unpack)
        };
        staging::publish_checked(&self.root, &slot, validate, extract)
    }

    fn install(&self, name: &str, download: &Download, required: &[&str]) -> Result<PathBuf> {
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        if name == "jdk" {
            let inputs = jdk::Inputs::pinned(&download.1)?;
            return self
                .install_checked(name, download, |dir| inputs.matches(dir, Some(&self.root)));
        }
        self.install_checked(name, download, |dir| staging::ready(dir, required))
    }

    #[cfg(test)]
    pub(crate) fn test_classpath(&self) -> Vec<PathBuf> {
        self.manifest
            .classpath
            .iter()
            .take(2)
            .map(|Download(url, sha)| {
                self.root
                    .join("downloads")
                    .join(sha)
                    .join(url.rsplit('/').next().unwrap())
            })
            .collect()
    }

    pub fn jdk_pin(&self) -> Result<&str> {
        self.manifest
            .jdk
            .get(&platform())
            .map(|jdk| jdk.1.as_str())
            .context("missing managed compiler pin")
    }

    // Only paths produced by download() qualify. That method checks the
    // full digest on every resolution, including offline cache hits.
    pub fn classpath_pin(&self, path: &Path) -> Option<&str> {
        let relative = path.strip_prefix(self.root.join("downloads")).ok()?;
        let pin = relative.parent()?.to_str()?;
        let filename = relative.file_name()?.to_str()?;
        self.manifest
            .java_dependencies()
            .find(|dep| dep.1 == pin && dep.0.rsplit('/').next() == Some(filename))
            .map(|dep| dep.1.as_str())
    }

    pub fn jdk(&self) -> Result<PathBuf> {
        let javac = format!("bin/javac{}", env::consts::EXE_SUFFIX);
        if let Some(dir) = env::var_os("RUST_FABRIC_JDK").map(PathBuf::from) {
            ensure!(
                dir.join(javac).is_file(),
                "RUST_FABRIC_JDK must point to a JDK 25 home"
            );
            return Ok(dir.canonicalize()?);
        }
        let host = platform();
        let download = self
            .manifest
            .jdk
            .get(&host)
            .with_context(|| format!("no managed JDK for {host}"))?;
        let home = if cfg!(target_os = "macos") {
            "Contents/Home/"
        } else {
            ""
        };
        let java = format!("{home}bin/java{}", env::consts::EXE_SUFFIX);
        let javac = format!("{home}{javac}");
        let modules = format!("{home}lib/modules");
        let dir = self.install("jdk", download, &[&java, &javac, &modules])?;
        Ok(dir.join(home))
    }

    pub fn gradle_home(&self) -> Result<PathBuf> {
        let inputs = gradle::Inputs::pinned(self)?;
        self.install_checked("gradle", &self.manifest.gradle, |dir| inputs.matches(dir))
    }

    /// Launch the pinned distribution with its own CLI and instrumentation agent.
    /// This path is shared by all hosts and never needs a shell script or JAVA_HOME.
    pub fn gradle(&self) -> Result<Command> {
        let version = versions()["gradle"];
        let cli = format!("lib/gradle-gradle-cli-main-{version}.jar");
        let home = self.gradle_home()?;
        let agent = home.join(format!(
            "lib/agents/gradle-instrumentation-agent-{version}.jar"
        ));
        let mut cmd = self.java("java")?;
        cmd.args(["--enable-native-access=ALL-UNNAMED", "-Xms64m", "-Xmx64m"])
            .arg(format!("-javaagent:{}", agent.display()))
            .arg("-jar")
            .arg(home.join(cli))
            .arg("--console=plain");
        if self.offline {
            cmd.arg("--offline");
        }
        Ok(cmd)
    }
    pub fn java(&self, tool: &str) -> Result<Command> {
        let home = self.jdk()?;
        let mut cmd = Command::new(
            home.join("bin")
                .join(format!("{tool}{}", env::consts::EXE_SUFFIX)),
        );
        cmd.env("JAVA_HOME", &home);
        Ok(cmd)
    }
    /// Prepare only linker inputs. Never run a foreign installer or ship the SDK in a mod.
    pub fn link_inputs(&self, target: &str) -> Result<PathBuf> {
        let system = include_str!("../templates/libSystem.tbd");
        let iconv = include_str!("../templates/libiconv.tbd");
        let key = match target {
            "linux-x86_64" => digest(
                self.manifest
                    .linux
                    .iter()
                    .map(|dep| dep.1.as_str())
                    .collect::<String>()
                    .as_bytes(),
            ),
            "windows-x86_64" => self.manifest.windows.1.clone(),
            _ => digest(format!("{system}\0{iconv}").as_bytes()),
        };
        let slot = format!("link-{target}-{}", &key[..16]);
        let required: &[&str] = match target {
            "windows-x86_64" => &["libkernel32.a", "libmsvcrt.a", "libws2_32.a"],
            "linux-x86_64" => &[
                "libc.so",
                "libc_nonshared.a",
                "libm.so",
                "libdl.so",
                "libpthread.so",
                "libld.so",
                "libgcc_s.so",
                "librt.so",
                "libutil.so",
            ],
            "macos-x86_64" | "macos-aarch64" => {
                &["libc.tbd", "libm.tbd", "libSystem.tbd", "libiconv.tbd"]
            }
            _ => bail!("unsupported linker target {target}"),
        };
        staging::publish(&self.root, &slot, required, |tmp| {
            match target {
                "windows-x86_64" => {
                    let archive = File::open(self.download(&self.manifest.windows)?)?;
                    let mut tar = tar::Archive::new(XzReader::new(archive, false));
                    for item in tar.entries()? {
                        let mut item = item?;
                        let path = item.path()?.into_owned();
                        if item.header().entry_type().is_file()
                            && path.extension().is_some_and(|s| s == "a")
                        {
                            item.unpack(tmp.join(path.file_name().unwrap()))?;
                        }
                    }
                }
                "linux-x86_64" => {
                    for dep in &self.manifest.linux {
                        linux_inputs(&self.download(dep)?, tmp)?;
                    }
                }
                _ => {
                    // On Apple hosts use the platform SDK. Elsewhere use a small
                    // text-based interface for the calls used by std and libc.
                    for name in ["libc.tbd", "libm.tbd", "libSystem.tbd"] {
                        fs::write(tmp.join(name), system)?;
                    }
                    // libc requests -liconv even when the final mod uses no converters.
                    fs::write(tmp.join("libiconv.tbd"), iconv)?;
                }
            }
            Ok(tmp.to_owned())
        })
    }

    pub fn bridge_classpath(
        &self,
        plan: &fabric_codegen::usage::Plan,
        custom_events: bool,
    ) -> Result<Vec<PathBuf>> {
        self.bridge_inputs(plan, custom_events)
            .map(|d| self.download(d))
            .collect()
    }

    fn bridge_inputs<'a>(
        &'a self,
        plan: &'a fabric_codegen::usage::Plan,
        custom_events: bool,
    ) -> impl Iterator<Item = &'a Download> {
        let commands = plan.includes("server.commands");
        let permissions = plan.includes("server.permissions");
        let protocol = plan.includes("protocol.api");
        let game = custom_events
            || protocol
            || plan.includes("content.builtin_packs")
            || plan.includes("content.datagen")
            || plan.includes("content.items")
            || plan.includes("content.custom_fluids")
            || plan.includes("content.transfer_api")
            || plan.includes("content.lookups")
            || plan.includes("content.getter")
            || plan.includes("content.table_read")
            || plan.includes("content.components")
            || plan.includes("content.biome_features")
            || plan.includes("content.attachments")
            || plan.includes("content.creative_tabs")
            || plan.includes("content.registry_sync")
            || plan.includes("content.rules")
            || plan.includes("content.menus")
            || plan.includes("content.game_event.emit.v1")
            || plan.includes("content.registry_tables")
            || plan.includes("content.blocks")
            || plan.includes("content.attribute_instances")
            || plan.includes("content.attributes.base.v1")
            || plan.includes("content.mobs")
            || plan.includes("server.context")
            || plan.includes("section.read")
            || plan.includes("client.sound.play.v1")
            || plan.includes("client.keys")
            || plan.includes("client.nearby_blocks")
            || !plan.events.is_empty()
            || plan.includes("table.items")
            || plan.includes("table.blocks");
        self.manifest
            .classpath
            .iter()
            .filter(move |Download(url, _)| {
                url.contains("/fabric-loader/")
                    || game
                        && (!url.contains("/fabric-api/")
                            || url.contains("/fabric-api-base/")
                            || plan.includes("content.components.default.v1")
                                && url.contains("/fabric-item-api-v1/")
                            || plan.includes("content.custom_fluids")
                                && url.contains("/fabric-rendering-fluids-v1/")
                            || plan.includes("content.transfer_api")
                                && (url.contains("/fabric-api-lookup-api-v1/")
                                    || url.contains("/fabric-transfer-api-v1/"))
                            || plan.includes("content.lookups")
                                && url.contains("/fabric-api-lookup-api-v1/")
                            || plan.includes("content.attachments")
                                && url.contains("/fabric-data-attachment-api-v1/")
                            || plan.includes("content.registry_sync")
                                && url.contains("/fabric-registry-sync-v0/")
                            || plan.includes("content.rules")
                                && url.contains("/fabric-game-rule-api-v1/")
                            || plan.includes("content.menus")
                                && url.contains("/fabric-menu-api-v1/")
                            || (plan.includes("content.mob_spawn")
                                || plan.includes("content.biome_features"))
                                && url.contains("/fabric-biome-api-v1/")
                            || (plan.includes("content.attributes.base.v1")
                                || plan.includes("content.mobs")
                                || plan.includes("content.block_entity"))
                                && url.contains("/fabric-object-builder-api-v1/")
                            || (plan.includes("content.getter")
                                || plan.includes("content.render_data"))
                                && url.contains("/fabric-block-getter-api-v2/")
                            || (plan.includes("content.registry_tables")
                                || plan.includes("content.table_read"))
                                && url.contains("/fabric-content-registries-v0/")
                            || (plan.includes("content.creative")
                                || plan.includes("content.creative_tabs"))
                                && url.contains("/fabric-creative-tab-api-v1/")
                            || plan.includes("client.sound.play.v1")
                                && url.contains("/fabric-sound-api-v1/")
                            || plan.includes("client.keys")
                                && url.contains("/fabric-key-mapping-api-v1/")
                            || commands && url.contains("/fabric-command-api-v2/")
                            || protocol && url.contains("/fabric-mod-protocol-api-v1/")
                            || (plan.includes("server.play")
                                || plan.includes("protocol.version")
                                || plan.includes("protocol.remote"))
                                && url.contains("/fabric-networking-api-v1/")
                            || permissions && url.contains("/fabric-permission-api-v1/")
                            || plan
                                .adapter_events()
                                .any(|e| url.contains(&format!("/{}/", e.module))))
            })
    }

    pub fn fabric_bundle(&self) -> Result<PathBuf> {
        self.download(&self.manifest.fabric_bundle)
    }

    pub fn static_inputs(&self) -> Result<[PathBuf; 3]> {
        let find = |part: &str| {
            self.manifest
                .classpath
                .iter()
                .find(|d| d.0.contains(part))
                .context("incomplete managed classpath")
                .and_then(|d| self.download(d))
        };
        Ok([
            find("/client.jar")?,
            self.fabric_bundle()?,
            find("/fabric-loader/")?,
        ])
    }

    pub fn vulkan_classpath(&self) -> Result<Vec<PathBuf>> {
        self.manifest
            .vulkan
            .iter()
            .map(|d| self.download(d))
            .collect()
    }

    pub fn mixin_classpath(&self) -> Result<Vec<PathBuf>> {
        self.manifest
            .mixin
            .iter()
            .map(|d| self.download(d))
            .collect()
    }

    pub fn classpath(&self) -> Result<Vec<PathBuf>> {
        self.manifest
            .classpath
            .iter()
            .map(|d| self.download(d))
            .collect()
    }
    pub fn doctor(&self) -> Result<()> {
        println!("Host: {}\nCache: {}", platform(), self.root.display());
        run(self.java("javac")?.arg("-version"))?;
        run(rust_command("rustup", self.offline).args(["target", "list", "--installed"]))?;
        println!("Verified {} Java dependencies", self.classpath()?.len());
        Ok(())
    }
}

// A rustup proxy may try to install the active toolchain before Cargo
// processes --offline. Keep this policy scoped to our child Rust tools.
pub(crate) const OFFLINE_RUST_ENV: [(&str, &str); 2] =
    [("RUSTUP_AUTO_INSTALL", "0"), ("CARGO_NET_OFFLINE", "true")];

pub(crate) fn rust_command(tool: &str, offline: bool) -> Command {
    let mut cmd = Command::new(tool);
    if offline {
        cmd.envs(OFFLINE_RUST_ENV);
    }
    cmd
}

pub fn run(cmd: &mut Command) -> Result<()> {
    let status = cmd.status().with_context(|| format!("executing {cmd:?}"))?;
    if !status.success() {
        bail!("{cmd:?} failed ({status})");
    }
    Ok(())
}

/// Keep the caller's artifact lock or game reservation until the producer
/// exits. Even after a decoding or log-write failure, its pipe can fill.
pub(crate) fn run_piped<T>(
    cmd: &mut Command,
    read: impl FnOnce(&mut BufReader<ChildStdout>) -> Result<T>,
) -> Result<(ExitStatus, T)> {
    let mut child = cmd.stdout(Stdio::piped()).spawn()?;
    drop(child.stdin.take());
    let output = child
        .stdout
        .take()
        .context("missing child output")
        .and_then(|stream| {
            let mut stdout = BufReader::new(stream);
            let result = read(&mut stdout);
            let drain = io::copy(&mut stdout, &mut io::sink());
            let value = result?;
            drain?;
            Ok(value)
        });
    let status = child.wait()?;
    Ok((status, output?))
}

pub fn digest(bytes: &[u8]) -> String {
    HEXLOWER.encode(&Sha256::digest(bytes))
}

pub fn versions() -> BTreeMap<&'static str, &'static str> {
    include_str!("../../../versions/26.4.1.properties")
        .lines()
        .filter_map(|s| s.split_once('='))
        .collect()
}

fn linux_inputs(package: &Path, output: &Path) -> Result<()> {
    let data = fs::read(package)?;
    let deb = object::read::archive::ArchiveFile::parse(data.as_slice())?;
    for member in deb.members() {
        let member = member?;
        if member.name() != b"data.tar.xz" {
            continue;
        }
        let mut archive = tar::Archive::new(XzReader::new(member.data(&*data)?, false));
        for entry in archive.entries()? {
            let mut entry = entry?;
            if !entry.header().entry_type().is_file() {
                continue;
            }
            let path = entry.path()?.into_owned();
            let name = match path.file_name().and_then(|x| x.to_str()) {
                Some("libc-2.31.so") => "libc.so",
                Some("libm-2.31.so") => "libm.so",
                Some("libutil-2.31.so") => "libutil.so",
                Some("libpthread-2.31.so") => "libpthread.so",
                Some("librt-2.31.so") => "librt.so",
                Some("libdl-2.31.so") => "libdl.so",
                Some("ld-2.31.so") => "libld.so",
                Some("libgcc_s.so.1") => "libgcc_s.so",
                Some("libc_nonshared.a") => "libc_nonshared.a",
                _ => continue,
            };
            entry.unpack(output.join(name))?;
        }
        return Ok(());
    }
    bail!("invalid Linux link input package");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, Write};

    #[test]
    fn independent_world_reads_select_only_their_own_module() -> Result<()> {
        use fabric_codegen::usage::{Mode, Selection};
        let tmp = tempfile::tempdir()?;
        let tools = Tools::in_directory(tmp.path(), true)?;
        for (key, getter, tables) in [
            ("content.render_read", true, false),
            ("content.biome_read", true, false),
            ("content.render_data", true, false),
            ("content.path_read", false, true),
            ("content.fire_read", false, true),
            ("content.fire_tag", false, true),
            ("content.blocks", false, false),
        ] {
            let plan = Selection::new(Mode::Selected, [key.to_string()].into()).plan()?;
            let has = |module: &str| {
                tools
                    .bridge_inputs(&plan, false)
                    .any(|Download(url, _)| url.contains(module))
            };
            assert_eq!(has("/fabric-block-getter-api-v2/"), getter, "{key}");
            assert_eq!(has("/fabric-content-registries-v0/"), tables, "{key}");
            assert!(!has("/fabric-api-lookup-api-v1/"), "{key}");
        }
        Ok(())
    }

    #[test]
    fn failed_reader_drains_the_pipe_and_waits_for_the_child() -> Result<()> {
        const CHILD: &str = "RUST_FABRIC_TEST_OUTPUT_CHILD";
        if env::var_os(CHILD).is_some() {
            let mut stdout = io::stdout().lock();
            stdout.write_all(b"\xff\n")?;
            // A producer that writes more than a pipeful after the bad line
            // must be able to finish before its caller sees the error.
            io::copy(&mut io::repeat(0).take(2 << 20), &mut stdout)?;
            stdout.flush()?;
            io::stderr().write_all(b"finished")?;
            return Ok(());
        }

        let root = tempfile::tempdir()?;
        let marker = root.path().join("completion");
        let mut child = Command::new(env::current_exe()?);
        child
            .arg("--nocapture")
            .arg("failed_reader_drains_the_pipe_and_waits_for_the_child")
            .env(CHILD, "1")
            .stderr(File::create(&marker)?);
        let error = run_piped(&mut child, |reader| {
            for line in reader.lines() {
                line?;
            }
            Ok(())
        })
        .unwrap_err();
        assert_eq!(
            error.downcast::<io::Error>()?.kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(fs::read(marker)?, b"finished");
        Ok(())
    }
}
