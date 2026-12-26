//! Private, content-pinned tool cache. No process-global JAVA_HOME or PATH edits.
mod dependencies;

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
    io::{self, Read},
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};
use tempfile::{NamedTempFile, tempdir_in};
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
    classpath: Vec<Download>,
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
        let dir = self.root.join("downloads").join(sha);
        fs::create_dir_all(&dir)?;
        let dest = dir.join(url.rsplit('/').next().unwrap());
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.join("download.lock"))?;
        lock.lock()?;
        if dest.is_file() && file_hash(&dest)? == *sha {
            return Ok(dest);
        }
        ensure!(
            !self.offline,
            "missing verified cache entry for {url}, run once without --offline"
        );
        eprintln!("Fetching {url}");
        let mut tmp = NamedTempFile::new_in(&dir)?;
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

    fn install(&self, name: &str, download: &Download, executable: &str) -> Result<PathBuf> {
        let base = self.root.join(format!("{name}-{}", &download.1[..16]));
        let dir = if name == "jdk" && cfg!(target_os = "macos") {
            base.join("Contents/Home")
        } else {
            base.clone()
        };
        if dir.join(executable).is_file() {
            return Ok(dir);
        }
        let archive = self.download(download)?;
        let temp = tempdir_in(&self.root)?;
        let file = File::open(archive)?;
        if download.0.ends_with(".zip") {
            ZipArchive::new(file)?.extract(temp.path())?;
        } else if download.0.ends_with(".xz") {
            tar::Archive::new(XzReader::new(file, false)).unpack(temp.path())?;
        } else {
            tar::Archive::new(GzDecoder::new(file)).unpack(temp.path())?;
        }
        let root = fs::read_dir(temp.path())?
            .filter_map(|p| p.ok())
            .map(|p| p.path())
            .find(|p| p.is_dir())
            .context("empty toolchain archive")?;
        if let Err(e) = fs::rename(root, &base)
            && !dir.join(executable).is_file()
        {
            return Err(e).context("installing toolchain");
        }
        ensure!(dir.join(executable).is_file(), "invalid {name} archive");
        Ok(dir)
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
            .classpath
            .iter()
            .chain(&self.manifest.mixin)
            .chain(&self.manifest.vulkan)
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
        self.install("jdk", download, &javac)
    }

    pub fn gradle_home(&self) -> Result<PathBuf> {
        let cli = format!("lib/gradle-gradle-cli-main-{}.jar", versions()["gradle"]);
        self.install("gradle", &self.manifest.gradle, &cli)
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
        let darwin = include_str!("../templates/libSystem.tbd");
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
            _ => digest(darwin.as_bytes()),
        };
        let out = self.root.join(format!("link-{target}-{}", &key[..16]));
        if out.is_dir() {
            return Ok(out);
        }
        let tmp = tempdir_in(&self.root)?;
        match target {
            "windows-x86_64" => {
                let archive = File::open(self.download(&self.manifest.windows)?)?;
                let mut tar = tar::Archive::new(XzReader::new(archive, false));
                for item in tar.entries()? {
                    let mut item = item?;
                    let path = item.path()?.into_owned();
                    if path.extension().is_some_and(|s| s == "a") {
                        item.unpack(tmp.path().join(path.file_name().unwrap()))?;
                    }
                }
                ensure!(
                    tmp.path().join("libkernel32.a").exists(),
                    "missing Windows import libraries"
                );
            }
            "linux-x86_64" => {
                for dep in &self.manifest.linux {
                    linux_inputs(&self.download(dep)?, tmp.path())?;
                }
            }
            _ => {
                // On Apple hosts use the platform SDK. Elsewhere use a small
                // text-based interface for the libSystem calls used by std.
                for name in ["libc.tbd", "libm.tbd", "libSystem.tbd"] {
                    fs::write(tmp.path().join(name), darwin)?;
                }
            }
        }
        if let Err(e) = fs::rename(tmp.path(), &out)
            && !out.is_dir()
        {
            return Err(e.into());
        }
        Ok(out)
    }
    pub fn bridge_classpath(&self, plan: &fabric_codegen::usage::Plan) -> Result<Vec<PathBuf>> {
        let commands = plan.includes("server.commands");
        let permissions = plan.includes("server.permissions");
        let game = plan.includes("server.context")
            || plan.includes("section.read")
            || plan.includes("client.nearby_blocks")
            || !plan.events.is_empty()
            || plan.includes("table.items")
            || plan.includes("table.blocks");
        self.manifest
            .classpath
            .iter()
            .filter(|Download(url, _)| {
                url.contains("/fabric-loader/")
                    || game
                        && (!url.contains("/fabric-api/")
                            || url.contains("/fabric-api-base/")
                            || commands && url.contains("/fabric-command-api-v2/")
                            || permissions && url.contains("/fabric-permission-api-v1/")
                            || plan
                                .events
                                .iter()
                                .any(|e| url.contains(&format!("/{}/", e.module))))
            })
            .map(|d| self.download(d))
            .collect()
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
            self.download(&self.manifest.fabric_bundle)?,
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
        run(Command::new("rustup").args(["target", "list", "--installed"]))?;
        println!("Verified {} Java dependencies", self.classpath()?.len());
        Ok(())
    }
}

pub fn run(cmd: &mut Command) -> Result<()> {
    let status = cmd.status().with_context(|| format!("executing {cmd:?}"))?;
    if !status.success() {
        bail!("{cmd:?} failed ({status})");
    }
    Ok(())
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
