//! Native build and metadata extraction. Never dlopen a foreign target.
pub(crate) mod assets;
mod exchange;
pub(crate) mod inputs;
use crate::tools::{self, Tools, digest, run};
use anyhow::{Context, Result, bail, ensure};
use cargo_metadata::{Message, MetadataCommand, Package};
use fabric_codegen::usage::{self, Mode, Selection};
use object::{Architecture, BinaryFormat, Object, ObjectKind, ObjectSection};
use serde::Deserialize;
use std::{
    collections::BTreeSet,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::Command,
};

pub const PLATFORMS: [&str; 4] = [
    "linux-x86_64",
    "windows-x86_64",
    "macos-x86_64",
    "macos-aarch64",
];

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ClientServices {
    pub options: bool,
    pub startup: bool,
    pub sections: bool,
    pub light: bool,
    pub leaf_coverage: bool,
    pub neighborhood: bool,
}

impl ClientServices {
    pub fn any(self) -> bool {
        self.needs_hooks() || self.neighborhood
    }

    pub fn needs_hooks(self) -> bool {
        self.options || self.startup || self.sections
    }

    pub fn lifecycle(self) -> bool {
        self.startup || self.sections
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Mod {
    #[serde(skip)]
    pub assets: assets::Assets,
    #[serde(skip)]
    pub client: ClientServices,
    pub package: String,
    pub id: String,
    pub class: String,
    pub namespace: String,
    pub symbol: String,
    pub artifact: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub license: Option<String>,
    pub version: Option<String>,
    #[serde(skip)]
    pub hooks: std::collections::BTreeMap<String, crate::hooks::Hook>,
    #[serde(skip)]
    pub flags: u8,
    #[serde(skip)]
    pub vulkan: bool,
    #[serde(skip)]
    pub ray_query: bool,
    #[serde(skip)]
    pub world: bool,
    #[serde(skip)]
    pub prepare: bool,
    #[serde(skip)]
    pub post: bool,
    #[serde(skip)]
    pub selection: Option<Selection>,
}

impl Mod {
    // Match #[fabric::init]. Another exported function can have a different ABI.
    fn dispatch_prefix(&self) -> Result<String> {
        let prefix = self.namespace.replace('_', "_1").replace('.', "_");
        ensure!(
            self.symbol == format!("rustfabric_{prefix}_initialize"),
            "initializer export does not match the mod namespace"
        );
        Ok(prefix)
    }

    pub fn vulkan_symbol(&self) -> String {
        // The namespace itself may end in `_initialize`. Remove only the ABI suffix.
        let base = self
            .symbol
            .strip_suffix("_initialize")
            .unwrap_or(&self.symbol);
        format!("{base}_vulkan_v4")
    }

    pub fn selection(&self) -> Result<&Selection> {
        self.selection
            .as_ref()
            .context("native library is missing the Cargo Fabric binding selection")
    }

    fn read(data: &[u8]) -> Result<Self> {
        ensure!(
            data.len() >= 9 && &data[..4] == b"RFM2",
            "invalid native mod record"
        );
        let size = u32::from_le_bytes(data[5..9].try_into()?) as usize;
        let mut m: Self =
            serde_json::from_slice(data.get(9..9 + size).context("truncated mod record")?)?;
        let rest = &data[9 + size..];
        let (length, rest) = rest
            .split_first_chunk::<4>()
            .context("missing binding selection")?;
        let length = u32::from_le_bytes(*length) as usize;
        let selected = rest.get(..length).context("truncated binding selection")?;
        if !selected.is_empty() {
            m.selection = Some(serde_json::from_slice(selected)?);
        }
        ensure!(
            rest[length..].iter().all(|b| *b == 0),
            "expected only one #[fabric::init] root"
        );
        m.flags = data[4];
        ensure!((1..=15).contains(&m.flags), "invalid initializer mask");
        for name in [&m.namespace, &m.id, &m.symbol, &m.class] {
            ensure!(
                !name.is_empty()
                    && name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)),
                "invalid mod metadata"
            );
        }
        ensure!(
            m.namespace.split('.').all(|part| !part.is_empty()),
            "invalid package"
        );
        Ok(m)
    }
}

pub struct Library {
    /// Absent when inspecting standalone bytes without Cargo provenance.
    pub compilation: Option<crate::build::Compilation>,
    pub platform: String,
    pub metadata: Mod,
    pub bytes: Vec<u8>,
}

/// Both a position-independent executable and a shared object report ET_DYN.
/// Check the loader's dynamic flags before accepting any bridge exports.
/// TODO: Check the equivalent loader restrictions on Windows and macOS using
/// their own native images. PE and Mach-O have no ELF dynamic segment.
fn check_elf_library(file: &object::read::elf::ElfFile64<'_>) -> Result<()> {
    use object::elf;
    use object::read::elf::{Dyn, ProgramHeader};

    let endian = file.endian();
    for header in file.elf_program_headers() {
        let Some(entries) = header.dynamic(endian, file.data())? else {
            continue;
        };
        for entry in entries {
            match entry.d_tag(endian) {
                elf::DT_NULL => return Ok(()),
                elf::DT_FLAGS_1 => {
                    let flags = elf::DynamicFlags1(entry.d_val(endian));
                    ensure!(
                        !flags.contains(elf::DF_1_PIE),
                        "expected an ELF shared library, found a position-independent executable"
                    );
                    ensure!(
                        !flags.contains(elf::DF_1_NOOPEN),
                        "ELF library forbids dynamic loading (DF_1_NOOPEN)"
                    );
                }
                _ => {}
            }
        }
        bail!("unterminated ELF dynamic segment");
    }
    bail!("missing ELF dynamic segment")
}

/// Ignore source paths, debug sections and symbol names. Match only marker
/// literals retained in a native library or a linked Rust test executable.
pub(crate) fn binding_keys(bytes: &[u8]) -> Result<BTreeSet<String>> {
    linked_keys(&object::File::parse(bytes)?, |_| Ok(()))
}

fn linked_keys(
    obj: &object::File<'_>,
    mut inspect: impl FnMut(&[u8]) -> Result<()>,
) -> Result<BTreeSet<String>> {
    let mut used = BTreeSet::new();
    for section in obj.sections() {
        if matches!(
            section.kind(),
            object::SectionKind::ReadOnlyData
                | object::SectionKind::ReadOnlyString
                | object::SectionKind::Data
        ) {
            let bytes = section.data()?;
            used.extend(usage::markers(bytes)?);
            inspect(bytes)?;
        }
    }
    Ok(used)
}

/// The ELF export iterator also returns data and hidden symbols. Generated
/// Rust entry points must be callable by name without a symbol version.
/// TODO: Verify executable sections and forwarding rules separately for PE
/// and Mach-O on Windows and macOS. Their export formats lack ELF type flags.
fn elf_entry(obj: &object::File<'_>, export: &object::Export<'_>) -> bool {
    use object::{ExportFlags, ExportTarget, ObjectSegment, elf};
    let ExportFlags::Elf {
        st_info,
        st_other,
        version_hidden: false,
        ..
    } = export.flags()
    else {
        return false;
    };
    let ExportTarget::Address { address } = export.target() else {
        return false;
    };
    // Use the image virtual address, not a file offset or a runtime pointer.
    // ELF permits a zero symbol size, so only require a mapped entry byte.
    st_info.st_type() == elf::STT_FUNC
        && matches!(st_info.st_bind(), elf::STB_GLOBAL | elf::STB_WEAK)
        && matches!(st_other.visibility(), elf::STV_DEFAULT | elf::STV_PROTECTED)
        && obj.segments().any(|segment| {
            segment.permissions().executable()
                && matches!(segment.data_range(address, 1), Ok(Some(_)))
        })
}

impl Library {
    /// Imported and packaged libraries must already be ready for execution.
    pub fn inspect(platform: &str, bytes: Vec<u8>) -> Result<Self> {
        let (lib, guards) = Self::inspect_compilation(platform, bytes)?;
        lib.finish(&guards)
    }

    fn finish(self, guards: &BTreeSet<String>) -> Result<Self> {
        ensure!(
            self.metadata.selection()?.mode != Mode::Probe,
            "cannot load a discovery library"
        );
        ensure!(
            guards.is_empty(),
            "unresolved binding guards in final {} library: {guards:?}",
            self.platform
        );
        Ok(self)
    }

    // Only the compiler may resolve linked guards with a subsequent build.
    fn inspect_compilation(platform: &str, bytes: Vec<u8>) -> Result<(Self, BTreeSet<String>)> {
        let obj = object::File::parse(bytes.as_slice())?;
        let (format, cpu) = match platform {
            "linux-x86_64" => (BinaryFormat::Elf, Architecture::X86_64),
            "windows-x86_64" => (BinaryFormat::Pe, Architecture::X86_64),
            "macos-x86_64" => (BinaryFormat::MachO, Architecture::X86_64),
            "macos-aarch64" => (BinaryFormat::MachO, Architecture::Aarch64),
            _ => bail!("unsupported target {platform}"),
        };
        ensure!(
            obj.format() == format
                && obj.architecture() == cpu
                && obj.kind() == ObjectKind::Dynamic,
            "wrong binary format for {platform}"
        );
        if let object::File::Elf64(file) = &obj {
            check_elf_library(file)?;
        }
        let section = obj
            .section_by_name(if format == BinaryFormat::MachO {
                "__rfmeta"
            } else {
                ".rfmeta"
            })
            .context("missing Rust Fabric metadata, add #[fabric::init] to the mod root")?;
        let mut metadata = Mod::read(section.data()?)?;
        if let Some(section) = obj.section_by_name(if format == BinaryFormat::MachO {
            "__rfhooks"
        } else {
            ".rfhooks"
        }) {
            metadata.hooks = crate::hooks::records(section.data()?)?;
        }
        let exports = obj.exports()?.collect::<object::Result<Vec<_>>>()?;
        let prefix = metadata.dispatch_prefix()?;
        let dispatch = format!("Java_{prefix}_NativeBridge_dispatch");
        let selection = metadata.selection()?;
        let plan = selection.plan()?;
        let has_dispatch = plan.probing() || !plan.events.is_empty();
        let filters = !plan.filters.is_empty();
        let mut symbols = vec![
            (metadata.symbol.clone(), true),
            (format!("{dispatch}Counts"), filters),
            (format!("{dispatch}Groups"), filters),
            (dispatch, has_dispatch),
        ];
        ensure!(
            !plan.includes("server.play") || metadata.flags & 1 != 0,
            "PLAY channels require a common ModInitializer"
        );
        for (method, service) in [
            ("commandDispatch", "server.commands"),
            ("playDispatch", "server.play"),
        ] {
            let name = format!("Java_{prefix}_NativeBridge_{method}");
            let selected = plan.probing() || plan.includes(service);
            symbols.push((
                format!("{name}WithEvents"),
                selected && plan.server_revisions(),
            ));
            symbols.push((name, selected && !plan.server_revisions()));
        }
        for (id, hook) in &metadata.hooks {
            if hook.panama() {
                symbols.push((format!("rustfabric_panama_{id}"), true));
            } else if hook.action != "reflect" {
                symbols.push((format!("Java_org_rustfabric_generated_H{id}_invoke"), true));
            }
        }
        let matches_export = |symbol: &str, required: bool| {
            let mut entries = exports.iter().filter(|e| {
                let object::NameOrOrdinal::Name(name) = e.name() else {
                    return false;
                };
                name == symbol.as_bytes()
                    || (format == BinaryFormat::MachO
                        && name.strip_prefix(b"_") == Some(symbol.as_bytes()))
            });
            if required {
                entries.any(|entry| format != BinaryFormat::Elf || elf_entry(&obj, entry))
            } else {
                entries.next().is_none()
            }
        };
        let client = ClientServices {
            options: plan.includes("client.options"),
            startup: plan.includes("client.startup"),
            sections: plan.includes("client.sections"),
            light: plan.includes("client.light"),
            leaf_coverage: plan.includes("client.leaf_coverage"),
            neighborhood: plan.includes("client.neighborhood"),
        };
        if metadata.flags & 2 != 0 {
            metadata.client = client;
        } else {
            ensure!(
                !client.any(),
                "client screens and section access require a ClientModInitializer"
            );
        }
        metadata.vulkan = plan.includes("vulkan.dispatch");
        symbols.push((
            format!("{}_device", metadata.vulkan_symbol()),
            metadata.vulkan,
        ));
        metadata.ray_query = metadata.vulkan && plan.includes("vulkan.ray_query");
        metadata.world = metadata.vulkan && plan.includes("vulkan.world");
        metadata.prepare = metadata.vulkan && plan.includes("vulkan.prepare");
        metadata.post = metadata.vulkan && plan.includes("vulkan.frame");
        ensure!(
            matches_export(&metadata.vulkan_symbol(), metadata.vulkan),
            "incorrect Vulkan hook export for {platform}"
        );
        for (symbol, required) in symbols {
            ensure!(
                matches_export(&symbol, required),
                "incorrect export set for {symbol} for {platform}"
            );
        }
        let resources = !plan.probing()
            && [
                "content.items",
                "content.mobs",
                "content.blocks",
                "content.data",
            ]
            .iter()
            .any(|key| plan.includes(key));
        let guards = linked_keys(&obj, |section| {
            if resources {
                metadata
                    .assets
                    .scan(section, &metadata.id, |key| plan.includes(key))?;
            }
            Ok(())
        })?;
        Ok((
            Self {
                platform: platform.into(),
                compilation: None,
                metadata,
                bytes,
            },
            guards,
        ))
    }
    pub fn filename(&self) -> String {
        let id = &self.metadata.id;
        match self.platform.as_str() {
            "windows-x86_64" => format!("{id}.dll"),
            "linux-x86_64" => format!("lib{id}.so"),
            _ => format!("lib{id}.dylib"),
        }
    }
}

pub struct Project {
    pub package: Package,
    pub target: PathBuf,
    pub root: PathBuf,
    pub features: Vec<String>,
    pub no_default_features: bool,
    pub full_api: bool,
    pub compiler: crate::build::Compiler,
}

impl Project {
    #[cfg(test)]
    pub fn find(package: Option<&str>, manifest: Option<&Path>) -> Result<Self> {
        Self::resolve(package, manifest, true)
    }

    pub fn resolve(package: Option<&str>, manifest: Option<&Path>, offline: bool) -> Result<Self> {
        let local_manifest = match manifest {
            Some(path) => Some(path.canonicalize()?),
            None => std::env::current_dir()?
                .ancestors()
                .map(|dir| dir.join("Cargo.toml"))
                .find(|path| path.is_file()),
        };
        let mut cmd = MetadataCommand::new();
        if offline {
            cmd.other_options(["--offline".to_owned()]);
            for (key, value) in tools::OFFLINE_RUST_ENV {
                cmd.env(key, value);
            }
        }
        if let Some(path) = manifest {
            cmd.manifest_path(path);
        }
        let meta = cmd.no_deps().exec()?;
        // With --no-deps, Cargo omits the resolve graph. Resolve the member
        // explicitly before applying the workspace-wide default.
        let local = meta.workspace_packages().into_iter().find(|p| {
            local_manifest.as_ref().is_some_and(|path| {
                p.manifest_path
                    .as_std_path()
                    .canonicalize()
                    .is_ok_and(|current| current == *path)
            })
        });
        let package = package.or_else(|| local.map(|p| p.name.as_str()));
        let candidates: Vec<_> = meta
            .workspace_packages()
            .into_iter()
            .filter(|p| {
                package.is_none_or(|name| p.name.as_str() == name)
                    && p.targets.iter().any(|t| t.is_cdylib())
            })
            .collect();
        let selected = match candidates.as_slice() {
            [p] => *p,
            [] => bail!("no matching cdylib, run cargo fabric init or select a mod with -p"),
            _ => meta
                .root_package()
                .filter(|p| candidates.contains(p))
                .or_else(|| {
                    candidates.iter().copied().find(|p| {
                        meta.workspace_metadata["fabric"]["default-mod"].as_str()
                            == Some(p.name.as_str())
                    })
                })
                .context("multiple mods, choose one with -p")?,
        };
        Ok(Self {
            package: selected.clone(),
            target: meta.target_directory.as_std_path().join("fabric"),
            compiler: Default::default(),
            features: Vec::new(),
            no_default_features: false,
            full_api: selected.metadata["fabric"]["full-api"]
                .as_bool()
                .unwrap_or(false),
            root: meta.workspace_root.into_std_path_buf(),
        })
    }

    pub fn enable_features(&self, cmd: &mut Command) {
        if self.no_default_features {
            cmd.arg("--no-default-features");
        }
        if !self.features.is_empty() {
            cmd.arg("--features").arg(self.features.join(","));
        }
    }

    pub fn build(
        &self,
        tools: &Tools,
        platform: &str,
        release: bool,
        native: bool,
    ) -> Result<Library> {
        self.build_targets(tools, &[platform], release, native)?
            .pop()
            .context("missing native library")
    }

    pub fn build_targets(
        &self,
        tools: &Tools,
        platforms: &[&str],
        release: bool,
        native: bool,
    ) -> Result<Vec<Library>> {
        let sources = inputs::Inputs::read(self)?;
        let libraries = platforms
            .iter()
            .map(|platform| self.build_target(tools, platform, release, native, &sources))
            .collect::<Result<_>>()?;
        sources.verify(self)?;
        Ok(libraries)
    }

    fn build_target(
        &self,
        tools: &Tools,
        platform: &str,
        release: bool,
        native: bool,
        inputs: &inputs::Inputs<'_>,
    ) -> Result<Library> {
        let is_host = platform == tools::platform();
        ensure!(is_host || !native, "native CPU builds are host only");
        let triple = match platform {
            "linux-x86_64" => "x86_64-unknown-linux-gnu",
            "windows-x86_64" if is_host => "x86_64-pc-windows-msvc",
            "windows-x86_64" => "x86_64-pc-windows-gnullvm",
            "macos-x86_64" => "x86_64-apple-darwin",
            "macos-aarch64" => "aarch64-apple-darwin",
            _ => bail!("unsupported platform {platform}, choose one of {PLATFORMS:?}"),
        };
        // Probe, selected and fallback builds use one toolchain. Check or
        // install each portable target once per packaging request.
        let portable_target = if native {
            None
        } else {
            ensure_target(triple, tools.offline)?;
            Some(triple)
        };
        let compile = |selection: &Selection| {
            self.compile(tools, platform, release, portable_target, inputs, selection)
        };
        let selection = if self.full_api {
            Selection::new(Mode::Full, BTreeSet::from(["full-api".to_owned()]))
        } else {
            let (_, calls) = compile(&Selection::new(Mode::Probe, BTreeSet::new()))?;
            let mode = if calls.contains("all") {
                Mode::Full
            } else {
                Mode::Selected
            };
            Selection::new(mode, calls)
        };
        Self::resolve_selection(selection, compile)
    }

    fn resolve_selection(
        mut selection: Selection,
        compile: impl Fn(&Selection) -> Result<(Library, BTreeSet<String>)>,
    ) -> Result<Library> {
        let (mut lib, mut remaining) = compile(&selection)?;
        if !remaining.is_empty()
            && remaining
                .iter()
                .all(|key| key.starts_with("filter.") || usage::linked_registration(key))
        {
            // Full builds skip discovery. Filters and opt-in services
            // are discovered in that build and enabled only for linked uses.
            selection.calls.append(&mut remaining);
            (lib, remaining) = compile(&selection)?;
        }
        if !remaining.is_empty() && selection.mode != Mode::Full {
            // Optimization can differ with a real method body. A reachable
            // discovery guard must never become a runtime error in a mod.
            eprintln!("Keeping the full Fabric API for unresolved calls {remaining:?}");
            selection.mode = Mode::Full;
            selection.calls.append(&mut remaining);
            (lib, remaining) = compile(&selection)?;
        }
        lib.finish(&remaining)
    }

    fn compile(
        &self,
        tools: &Tools,
        platform: &str,
        release: bool,
        portable_target: Option<&str>,
        inputs: &inputs::Inputs<'_>,
        selection: &Selection,
    ) -> Result<(Library, BTreeSet<String>)> {
        let native = portable_target.is_none();
        let mut build = tools::rust_command("cargo", tools.offline);
        let target = if selection.mode == Mode::Probe {
            "probe"
        } else if native {
            "local"
        } else {
            "portable"
        };
        let target = self.target.join(target);
        inputs.configure(&mut build);
        crate::coverage::prepare_bindings(tools, &self.target, selection, &mut build)?;
        // A per-mod install name in RUSTFLAGS would rebuild every dependency
        // each time the user switches between mods in the same workspace.
        let install_name = !native && platform.starts_with("macos");
        let mut library_flags = self.compiler.args.clone();
        build
            .arg(if install_name || !library_flags.is_empty() {
                "rustc"
            } else {
                "build"
            })
            .arg("--manifest-path")
            .arg(&self.package.manifest_path)
            .args(["--lib", "--message-format=json-render-diagnostics"])
            .arg("--target-dir")
            .arg(&target);
        self.enable_features(&mut build);
        if tools.offline {
            build.arg("--offline");
        }
        let compilation = self.compiler.compilation(release, native);
        compilation.configure(&mut build, &self.compiler);
        let mut flags = vec!["-Dwarnings".to_owned()];
        if let Some(triple) = portable_target {
            build.args(["--target", triple]);
            if triple.ends_with("msvc") {
                flags.push("-Ctarget-feature=+crt-static".into());
            } else if platform.starts_with("macos") && cfg!(target_os = "macos") {
                build.env("MACOSX_DEPLOYMENT_TARGET", "11.0");
                library_flags.push(format!(
                    "-Clink-arg=-Wl,-install_name,@rpath/lib{}.dylib",
                    self.package.name
                ));
            } else {
                let libs = tools.link_inputs(platform)?;
                flags.extend([
                    "-Clinker=rust-lld".into(),
                    format!("-Lnative={}", libs.display()),
                ]);
                match platform {
                    "linux-x86_64" => flags.extend(
                        [
                            "-Clink-arg=-lc_nonshared",
                            "-Clink-arg=-lld",
                            "-Clink-arg=--no-undefined",
                        ]
                        .map(str::to_owned),
                    ),
                    "windows-x86_64" => flags.push("-Clink-self-contained=yes".into()),
                    _ => {
                        build
                            .env("MACOSX_DEPLOYMENT_TARGET", "11.0")
                            .env("SDKROOT", libs);
                        library_flags.push("-Clink-arg=-install_name".into());
                        library_flags
                            .push(format!("-Clink-arg=@rpath/lib{}.dylib", self.package.name));
                    }
                }
            }
        } else {
            flags.push("-Ctarget-cpu=native".into());
        }
        if !library_flags.is_empty() {
            build.arg("--").args(library_flags);
        }
        build
            .env("CARGO_ENCODED_RUSTFLAGS", flags.join("\x1f"))
            .env_remove("RUSTFLAGS");
        eprintln!(
            "Building {} for {platform} ({:?})",
            self.package.name, selection.mode
        );
        let slot = inputs.lock(&target, platform)?;
        let (status, path) = tools::run_piped(&mut build, |reader| {
            let mut path = None;
            for message in Message::parse_stream(reader) {
                match message? {
                    Message::CompilerArtifact(a)
                        if a.package_id == self.package.id && a.target.is_cdylib() =>
                    {
                        path = a
                            .filenames
                            .into_iter()
                            .find(|p| matches!(p.extension(), Some("so" | "dylib" | "dll")));
                    }
                    Message::TextLine(line) => writeln!(io::stderr(), "{line}")?,
                    _ => {}
                }
            }
            Ok(path)
        })?;
        ensure!(status.success(), "native build failed for {platform}");
        let path = path.context("Cargo produced no shared library")?;
        let bytes = fs::read(path)?;
        // Inspection only reads our copy. Let the next build replace Cargo's output.
        drop(slot);
        let (mut lib, guards) = Library::inspect_compilation(platform, bytes)?;
        lib.compilation = Some(compilation);
        ensure!(
            lib.metadata.selection()? == selection,
            "Cargo compiled a stale binding selection for {platform}"
        );
        Ok((lib, guards))
    }

    fn provenance(&self, lib: &Library) -> Result<String> {
        let revision = Command::new("git")
            .current_dir(&self.root)
            .args(["rev-parse", "HEAD"])
            .output()?;
        ensure!(
            revision.status.success(),
            "native artifact exchange requires a Git revision"
        );
        Ok(format!(
            "rf5 {} {} {} {} {} {} {}",
            String::from_utf8(revision.stdout)?.trim(),
            digest(&fs::read(self.root.join("Cargo.lock"))?),
            self.package.name,
            self.package.version,
            lib.platform,
            digest(&serde_json::to_vec(&(
                &self.compiler,
                &self.features,
                self.no_default_features,
                self.full_api
            ))?),
            digest(&lib.bytes)
        ))
    }
    pub fn export(&self, lib: &Library, dir: &Path) -> Result<()> {
        ensure!(
            lib.metadata.selection()?.mode != Mode::Probe,
            "cannot export a discovery library"
        );
        ensure!(
            lib.compilation == Some(self.compiler.compilation(true, false)),
            "only portable builds can be exported"
        );
        let provenance = self.provenance(lib)?;
        exchange::write(dir, &lib.platform, &lib.bytes, &provenance)
    }
    pub fn import(&self, platform: &str, dir: &Path) -> Result<Library> {
        let (bytes, receipt) = exchange::read(dir, platform)?;
        let mut lib = Library::inspect(platform, bytes)?;
        ensure!(
            self.provenance(&lib)? == receipt,
            "mismatched source revision, lockfile, build options or checksum for {platform}"
        );
        // The native command always exports portable builds. Provenance
        // includes the profile override and the binary digest.
        lib.compilation = Some(self.compiler.compilation(true, false));
        Ok(lib)
    }
}

fn ensure_target(triple: &str, offline: bool) -> Result<()> {
    let check = tools::rust_command("rustc", offline)
        .args(["--print", "target-libdir", "--target", triple])
        .output()?;
    if check.status.success() && Path::new(String::from_utf8(check.stdout)?.trim()).is_dir() {
        return Ok(());
    }
    ensure!(!offline, "offline, install the Rust target {triple} first");
    run(Command::new("rustup").args(["target", "add", triple]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(all(target_os = "linux", target_arch = "x86_64", target_env = "gnu"))]
    #[test]
    #[ignore = "uses the host C compiler and ELF linker"]
    fn checked_linux_library_kind() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let source = tmp.path().join("fixture.c");
        let output = tmp.path().join("fixture");
        fs::write(
            &source,
            "int fixture_initializer(void) { return 1; }\nint main(void) { return 0; }\n",
        )?;
        // The loadable controls must reach the next validation step. The
        // other two must fail before reading any Fabric records.
        let missing = "missing Rust Fabric metadata";
        for (options, reason) in [
            (&["-fPIC", "-shared"][..], missing),
            (&["-fPIC", "-shared", "-Wl,-z,now"], missing),
            (
                &["-fPIE", "-pie", "-rdynamic"],
                "position-independent executable",
            ),
            (&["-fPIC", "-shared", "-Wl,-z,nodlopen"], "DF_1_NOOPEN"),
        ] {
            run(Command::new("cc")
                .args(options)
                .arg(&source)
                .arg("-o")
                .arg(&output))?;
            let bytes = fs::read(&output)?;
            let obj = object::File::parse(bytes.as_slice())?;
            assert_eq!(obj.kind(), ObjectKind::Dynamic);
            let exports = obj.exports()?.collect::<object::Result<Vec<_>>>()?;
            assert!(exports.iter().any(|export| matches!(
                export.name(),
                object::NameOrOrdinal::Name(name) if name == b"fixture_initializer"
            )));
            let error = Library::inspect("linux-x86_64", bytes)
                .err()
                .context("accepted a fixture without Fabric metadata")?;
            assert!(error.to_string().contains(reason), "{options:?}: {error}");
        }
        Ok(())
    }

    #[test]
    fn member_manifest_takes_precedence_over_the_workspace_default() -> Result<()> {
        let manifest =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/lifecycle/Cargo.toml");
        let project = Project::find(None, Some(&manifest))?;
        assert_eq!(project.package.name.as_str(), "lifecycle-fixture");
        let override_mod = Project::find(Some("hello-world"), Some(&manifest))?;
        assert_eq!(override_mod.package.name.as_str(), "hello-world");
        Ok(())
    }

    #[test]
    fn initializer_must_belong_to_the_generated_namespace() -> Result<()> {
        let mut metadata: Mod = serde_json::from_value(serde_json::json!({
            "package":"hello-world", "id":"hello-world", "class":"HelloWorld",
            "namespace":"dev.rustfabric.hello_0world",
            "symbol":"rustfabric_dev_rustfabric_hello_10world_initialize"
        }))?;
        assert_eq!(metadata.dispatch_prefix()?, "dev_rustfabric_hello_10world");
        metadata.symbol = "Java_dev_rustfabric_hello_10world_NativeBridge_dispatch".into();
        assert!(metadata.dispatch_prefix().is_err());
        Ok(())
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    #[ignore = "builds a portable Linux HelloWorld library"]
    fn checked_linux_exports() -> Result<()> {
        use object::{LittleEndian, ObjectSymbol, elf};
        type Symbol = elf::Sym64<LittleEndian>;

        let platform = "linux-x86_64";
        let project = Project::find(Some("hello-world"), None)?;
        let lib = project.build(&Tools::new(false)?, platform, true, false)?;
        let obj = object::File::parse(lib.bytes.as_slice())?;
        let (table, _) = obj
            .section_by_name(".dynsym")
            .unwrap()
            .file_range()
            .unwrap();
        let initializer = obj
            .dynamic_symbols()
            .find(|s| s.name().ok() == Some(lib.metadata.symbol.as_str()))
            .unwrap();
        let offset = table as usize + initializer.index().0 * size_of::<Symbol>();
        let altered = |edit: fn(&mut Symbol)| {
            let mut bytes = lib.bytes.clone();
            let (entry, _) = object::pod::from_bytes_mut(&mut bytes[offset..]).unwrap();
            edit(entry);
            Library::inspect(platform, bytes)
        };

        altered(|e| e.st_other = elf::STV_PROTECTED.into())?;
        altered(|e| e.set_st_info(elf::STB_WEAK, elf::STT_FUNC))?;
        altered(|e| e.st_size.set(LittleEndian, 0))?;
        assert!(altered(|e| e.st_other = elf::STV_HIDDEN.into()).is_err());
        assert!(altered(|e| e.st_other = elf::STV_INTERNAL.into()).is_err());
        assert!(altered(|e| e.set_st_info(elf::STB_GLOBAL, elf::STT_OBJECT)).is_err());
        assert!(altered(|e| e.st_shndx.set(LittleEndian, elf::SHN_UNDEF)).is_err());
        assert!(altered(|e| e.st_shndx.set(LittleEndian, elf::SHN_ABS)).is_err());
        assert!(altered(|e| e.st_value.set(LittleEndian, u64::MAX)).is_err());
        Ok(())
    }

    // TODO: Exercise restored Windows and macOS outputs once portable checks
    // resume. This control only uses the Linux fixture toolchain.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    #[ignore = "builds portable Linux usage-fixture libraries"]
    fn checked_linux_binding_guards() -> Result<()> {
        let platform = "linux-x86_64";
        let tools = Tools::new(false)?;
        let mut project = Project::find(Some("usage-fixture"), None)?;
        project.features.push("tick".into());
        let selected = project.build(&tools, platform, true, false)?;
        assert_eq!(selected.metadata.selection()?.mode, Mode::Selected);

        // Exercise a real selection miss. The compiler needs the omitted event
        // to drive fallback, but a consumer cannot repair this same artifact.
        let inputs = inputs::Inputs::read(&project)?;
        let empty = Selection::new(Mode::Selected, BTreeSet::new());
        let full = Project::resolve_selection(empty, |selection| {
            let (lib, guards) = project.compile(
                &tools,
                platform,
                true,
                Some("x86_64-unknown-linux-gnu"),
                &inputs,
                selection,
            )?;
            if selection.mode == Mode::Selected {
                let event = "event.ClientTickEvents.END_CLIENT_TICK";
                assert!(guards.contains(event));
                let error = Library::inspect(platform, lib.bytes.clone())
                    .err()
                    .context("accepted an unresolved event guard")?;
                assert!(error.to_string().contains(event), "{error}");
            }
            Ok((lib, guards))
        })?;
        assert_eq!(full.metadata.selection()?.mode, Mode::Full);
        let dir = tempfile::tempdir()?;
        for lib in [selected, full] {
            project.export(&lib, dir.path())?;
            let imported = project.import(platform, dir.path())?;
            assert_eq!(imported.metadata, lib.metadata);
            assert_eq!(imported.bytes, lib.bytes);
        }
        Ok(())
    }

    #[test]
    fn rejects_truncation_and_bad_masks() {
        for invalid in [b"" as &[u8], b"RFM2", b"RFM2\x02\x7f\0\0\0{}"] {
            assert!(Mod::read(invalid).is_err());
        }
        assert!(Library::inspect("linux-x86_64", vec![0; 128]).is_err());
    }
}
