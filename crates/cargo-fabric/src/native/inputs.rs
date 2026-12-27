//! Track the mod separately from its dependencies. Cargo normally uses file
//! modification times, which can survive unpacking a different source archive.
//! The init macro reads the stamp with option_env! in the mod's own crate.
//! Changing RUSTFLAGS instead would also invalidate every dependency.
use super::Project;
use crate::{file_lock::FileLock, tools};
use anyhow::{Context, Result};
use data_encoding::HEXLOWER;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering},
    },
};

pub(crate) struct Inputs<'a> {
    library: &'a str,
    stamp: Stamp,
    uncached: OnceLock<String>,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Stamp {
    digest: String,
    incomplete: bool,
}

impl<'a> Inputs<'a> {
    pub fn read(project: &'a Project) -> Result<Self> {
        let lib = project
            .package
            .targets
            .iter()
            .find(|t| t.is_cdylib())
            .context("expected a cdylib target")?;
        Ok(Self {
            library: &lib.name,
            uncached: OnceLock::new(),
            stamp: fingerprint(
                project.package.manifest_path.as_std_path(),
                lib.src_path.as_std_path(),
                &project.target,
            )?,
        })
    }

    /// Do not walk unrelated source directories outside the package. Their
    /// files can change without a timestamp change, so conservatively refresh
    /// just the mod. Reuse this value across discovery and final compilation.
    fn cargo_stamp(&self) -> &str {
        if !self.stamp.incomplete {
            return &self.stamp.digest;
        }
        self.uncached.get_or_init(|| {
            static REQUEST: AtomicU64 = AtomicU64::new(0);
            eprintln!(
                "Rechecking {} because some source paths are outside the scanned directories",
                self.library
            );
            let request = REQUEST.fetch_add(1, Ordering::Relaxed);
            let unique = format!(
                "{}:{}:{request}:{:?}",
                self.stamp.digest,
                std::process::id(),
                std::time::SystemTime::now()
            );
            tools::digest(unique.as_bytes())
        })
    }

    pub fn configure(&self, cargo: &mut std::process::Command) {
        cargo.env("RUST_FABRIC_MOD_INPUT", self.cargo_stamp());
    }

    pub fn verify(&self, project: &Project) -> Result<()> {
        anyhow::ensure!(
            self.stamp == Inputs::read(project)?.stamp,
            "mod sources changed during compilation, retry"
        );
        Ok(())
    }

    /// Cargo releases its output lock before we can read the library. Two
    /// workspaces can share that path even if their package IDs are distinct.
    fn lock_path(&self, target: &Path, platform: &str) -> PathBuf {
        // A shared cache can reside on a case-insensitive volume.
        let name = self.library.replace('-', "_").to_lowercase();
        let key = tools::digest(name.as_bytes());
        target.join(".locks").join(format!("{platform}-{key}.lock"))
    }

    pub(super) fn lock(&self, target: &Path, platform: &str) -> Result<FileLock> {
        fs::create_dir_all(target.join(".locks"))?;
        Ok(FileLock::acquire(&self.lock_path(target, platform))?)
    }
}

fn fingerprint(manifest: &Path, lib: &Path, target: &Path) -> Result<Stamp> {
    let package = manifest.parent().context("missing package root")?;
    let source = lib.parent().context("missing library directory")?;
    let root = package.canonicalize()?;
    let dir = source.canonicalize()?;
    let mut sources = Sources::default();
    sources.files.extend([manifest.to_owned(), lib.to_owned()]);
    // Only recurse into the library's source directory. A custom lib.rs can
    // live beside Cargo.toml or outside the package altogether.
    let target = output_path(target)?;
    if dir.starts_with(&root) && !dir.starts_with(&target) {
        // Walking the resolved directory misses a link in src itself. A
        // retarget and restore can leave every source file unchanged.
        #[cfg(target_os = "linux")]
        if source != dir {
            for path in source.ancestors().take_while(|p| p.starts_with(package)) {
                if path.symlink_metadata()?.is_symlink() {
                    sources
                        .links
                        .insert((path.to_owned(), path.canonicalize()?));
                }
            }
        }
        sources.collect(&root, &dir, &target)?;
    } else {
        sources.links.insert((lib.to_owned(), dir));
        sources.incomplete = true;
    }
    let mut sha = Sha256::new();
    sha.update(b"rust-fabric/mod-source/v1");
    for path in sources.files {
        // Include the absolute identity for env!("CARGO_MANIFEST_DIR") across
        // checkouts. No path or stamp is added to the published ABI or JAR.
        hash_path(&mut sha, &path);
        #[cfg(target_os = "linux")]
        hash_revision(&mut sha, &path.metadata()?);
        sha.update(tools::file_hash(&path).with_context(|| format!("reading {}", path.display()))?);
    }
    // Retargeting a module alias changes the build even when both destinations
    // were already reachable through other paths.
    for (alias, destination) in sources.links {
        sha.update(b"link");
        #[cfg(target_os = "linux")]
        hash_revision(&mut sha, &alias.symlink_metadata()?);
        hash_path(&mut sha, &alias);
        hash_path(&mut sha, &destination);
    }
    Ok(Stamp {
        digest: HEXLOWER.encode(&sha.finalize()),
        incomplete: sources.incomplete,
    })
}

// A first build can start through a workspace alias before target/fabric
// exists. Resolve its deepest existing ancestor just as we do source paths.
fn output_path(target: &Path) -> Result<PathBuf> {
    for parent in target.ancestors() {
        match parent.canonicalize() {
            Ok(base) => return Ok(base.join(target.strip_prefix(parent)?)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(error).with_context(|| format!("resolving {}", parent.display()));
            }
        }
    }
    Ok(std::env::current_dir()?.join(target))
}

// Rustc can read B after we stamp A, including in an interrupted build.
// Restoring A with a historical mtime must not reuse B under that same key.
// The extra file identity and change time stay private to Cargo.
// TODO: verify equivalent file identity and change times on Windows and macOS.
#[cfg(target_os = "linux")]
fn hash_revision(sha: &mut Sha256, info: &fs::Metadata) {
    use std::os::unix::fs::MetadataExt;

    sha.update(info.dev().to_le_bytes());
    sha.update(info.ino().to_le_bytes());
    sha.update(info.ctime().to_le_bytes());
    sha.update(info.ctime_nsec().to_le_bytes());
}

fn hash_path(sha: &mut Sha256, path: &Path) {
    let name = path.as_os_str().as_encoded_bytes();
    sha.update((name.len() as u64).to_le_bytes());
    sha.update(name);
}

#[derive(Default)]
struct Sources {
    files: BTreeSet<PathBuf>,
    links: BTreeSet<(PathBuf, PathBuf)>,
    incomplete: bool,
}

impl Sources {
    fn collect(&mut self, root: &Path, start: &Path, target: &Path) -> Result<()> {
        let mut seen = BTreeSet::new();
        let mut dirs = vec![start.to_owned()];
        while let Some(dir) = dirs.pop() {
            if !seen.insert(dir.clone()) {
                continue;
            }
            for entry in fs::read_dir(&dir).with_context(|| format!("listing {}", dir.display()))? {
                let entry = entry?;
                let mut path = entry.path();
                let mut kind = entry.file_type()?;
                let recurse = dir != root || entry.file_name() == "src";
                let rust = path.extension().is_some_and(|ext| ext == "rs");
                if kind.is_symlink() {
                    let dest = match path.canonicalize() {
                        Ok(dest) => dest,
                        Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                        Err(error) => {
                            return Err(error).with_context(|| {
                                format!("resolving source link {}", path.display())
                            });
                        }
                    };
                    if dest.starts_with(target) {
                        continue;
                    }
                    kind = dest.symlink_metadata()?.file_type();
                    if !(kind.is_dir() && recurse || kind.is_file() && rust) {
                        continue;
                    }
                    self.links.insert((path.clone(), dest.clone()));
                    if kind.is_file() {
                        // Hash an explicitly linked Rust file, including external
                        // ones, but never discover inputs in its parent directory.
                        self.files.insert(path);
                        continue;
                    }
                    if seen.contains(&dest) {
                        continue;
                    }
                    // Do not expand an alias into a parent of the build outputs
                    // or scan unrelated files outside this package.
                    if !dest.starts_with(root) || dest == root || target.starts_with(&dest) {
                        self.incomplete = true;
                        continue;
                    }
                    path = dest;
                }
                if kind.is_dir() && recurse && path != target {
                    dirs.push(path);
                } else if kind.is_file() && rust {
                    self.files.insert(path);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    #[test]
    fn only_writers_of_the_same_library_share_a_lock() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let inputs = |library| Inputs {
            library,
            stamp: Stamp::default(),
            uncached: OnceLock::new(),
        };
        let first = inputs("some-mod").lock(dir.path(), "linux-x86_64")?;
        let alias = inputs("Some_Mod").lock_path(dir.path(), "linux-x86_64");
        assert!(matches!(
            FileLock::try_existing(&alias),
            Err(fs::TryLockError::WouldBlock)
        ));
        let _other = inputs("other").lock(dir.path(), "linux-x86_64")?;
        let _mac = inputs("some-mod").lock(dir.path(), "macos-x86_64")?;
        drop(first);
        let _retry = FileLock::try_existing(&alias)?;
        Ok(())
    }

    #[test]
    fn content_and_root_identity_survive_restored_timestamps() -> Result<()> {
        let parent = tempfile::tempdir()?;
        let mut stamps = Vec::new();
        for name in ["a", "b"] {
            let root = parent.path().join(name);
            let manifest = root.join("Cargo.toml");
            let lib = root.join("code/mod.rs");
            let source = root.join("code/nested/body.rs");
            let target = root.join("code/build/fabric");
            fs::create_dir_all(source.parent().unwrap())?;
            fs::create_dir_all(&target)?;
            fs::write(&manifest, "[package]")?;
            fs::write(&lib, "mod nested;")?;
            fs::write(&source, "fn a() {}")?;
            let read = || fingerprint(&manifest, &lib, &target);
            let initial = read()?;
            let mtime = fs::metadata(&source)?.modified()?;
            fs::write(target.join("generated.rs"), "ignored")?;
            fs::write(root.join("unrelated.rs"), "ignored")?;
            assert_eq!(initial, read()?);
            fs::File::options()
                .write(true)
                .open(&source)?
                .set_modified(SystemTime::UNIX_EPOCH)?;
            // A metadata change may conservatively invalidate the mod once.
            // The next unchanged scan must be stable.
            let historical = read()?;
            assert_eq!(historical, read()?);
            #[cfg(not(target_os = "linux"))]
            assert_eq!(initial, historical);
            fs::write(&source, "fn b() {}")?;
            fs::File::options()
                .write(true)
                .open(&source)?
                .set_modified(mtime)?;
            assert_ne!(initial, read()?);
            stamps.push(initial);
        }
        assert_ne!(stamps[0], stamps[1]);
        Ok(())
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn reverting_an_in_flight_edit_does_not_reuse_its_cargo_key() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let lib = root.join("src/lib.rs");
        let manifest = root.join("Cargo.toml");
        fs::create_dir(root.join("src"))?;
        fs::write(&manifest, "[package]")?;
        let edit = |source: &str| -> Result<()> {
            let file = tempfile::NamedTempFile::new_in(root)?;
            fs::write(file.path(), source)?;
            file.as_file().set_modified(SystemTime::UNIX_EPOCH)?;
            file.persist(&lib)?;
            Ok(())
        };
        let read = || -> Result<Inputs<'static>> {
            Ok(Inputs {
                library: "demo",
                stamp: fingerprint(&manifest, &lib, &root.join("target/fabric"))?,
                uncached: OnceLock::new(),
            })
        };

        edit("fn a() {}")?;
        let initial = read()?;
        let original = fs::File::open(&lib)?;
        // A compiler launched with initial.cargo_stamp() could observe B.
        edit("fn b() {}")?;
        assert_ne!(initial.stamp, read()?.stamp);
        edit("fn a() {}")?;
        let restored = read()?;
        assert_eq!(
            original.metadata()?.modified()?,
            lib.metadata()?.modified()?
        );
        assert_ne!(initial.stamp, restored.stamp);
        assert_ne!(initial.cargo_stamp(), restored.cargo_stamp());
        assert_eq!(restored.cargo_stamp(), read()?.cargo_stamp());
        Ok(())
    }

    #[test]
    fn root_library_does_not_walk_arbitrary_siblings() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let lib = root.join("root.rs");
        let manifest = root.join("Cargo.toml");
        fs::write(&manifest, "[package]")?;
        fs::write(&lib, "mod a;")?;
        let read = || fingerprint(&manifest, &lib, &root.join("target/fabric"));
        let initial = read()?;
        fs::create_dir(root.join("other"))?;
        fs::write(root.join("other/lib.rs"), "unrelated")?;
        assert_eq!(initial, read()?);
        fs::write(root.join("a.rs"), "pub fn a() {}")?;
        assert_ne!(initial, read()?);
        fs::create_dir(root.join("src"))?;
        let previous = read()?;
        fs::write(root.join("src/nested.rs"), "pub fn extra() {}")?;
        assert_ne!(previous, read()?);
        Ok(())
    }

    #[test]
    fn a_library_outside_the_package_never_scans_its_neighbors() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("project");
        fs::create_dir(&root)?;
        let manifest = root.join("Cargo.toml");
        let lib = root.join("../external.rs");
        fs::write(&manifest, "[package]")?;
        fs::write(&lib, "fn a() {}")?;
        let read = || fingerprint(&manifest, &lib, &root.join("target/fabric"));
        let initial = read()?;
        fs::write(dir.path().join("other.rs"), "unrelated")?;
        assert_eq!(initial, read()?);
        fs::write(&lib, "fn b() {}")?;
        assert_ne!(initial, read()?);
        Ok(())
    }
}

#[cfg(all(test, target_os = "linux"))]
mod linked_tests {
    // TODO: exercise platform-native directory aliases and timestamp resolution
    // separately on Windows and macOS. These fixtures use Linux symlinks.
    use super::*;
    use std::{
        os::unix::fs::symlink,
        time::{Duration, UNIX_EPOCH},
    };

    #[test]
    fn reverted_source_directory_link_invalidates_the_build() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let src = root.join("src");
        let manifest = root.join("Cargo.toml");
        fs::write(&manifest, "[package]")?;
        for name in ["a", "b"] {
            fs::create_dir(root.join(name))?;
            fs::write(root.join(name).join("lib.rs"), format!("fn {name}() {{}}"))?;
        }
        let read = || fingerprint(&manifest, &src.join("lib.rs"), &root.join("target/fabric"));
        symlink("a", &src)?;
        let initial = read()?;
        // Keep the old link allocated so this also works with a coarse clock.
        fs::rename(&src, root.join("saved"))?;
        symlink("b", &src)?;
        assert_ne!(initial, read()?);
        fs::remove_file(&src)?;
        symlink("a", &src)?;
        let restored = read()?;
        assert_ne!(initial, restored);
        assert_eq!(restored, read()?);
        Ok(())
    }

    #[test]
    fn linked_modules_detect_old_and_future_same_size_edits() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().join("project");
        let alias = temp.path().join("workspace");
        let src = root.join("src");
        let target = root.join("target/fabric");
        fs::create_dir_all(&src)?;
        fs::create_dir_all(&target)?;
        fs::create_dir(root.join("shared"))?;
        symlink(&root, &alias)?;
        symlink("../shared", src.join("model"))?;
        symlink("../src", root.join("shared/back"))?;
        symlink("../target/fabric", src.join("output"))?;
        fs::write(root.join("Cargo.toml"), "[package]")?;
        fs::write(root.join("Cargo.lock"), "unchanged")?;
        fs::write(src.join("lib.rs"), "mod model;")?;
        let read = || {
            fingerprint(
                &alias.join("Cargo.toml"),
                &alias.join("src/lib.rs"),
                &alias.join("target/fabric"),
            )
        };
        let module = root.join("shared/mod.rs");
        for seconds in [1_000_000_000, 4_102_444_800] {
            let stamp = UNIX_EPOCH + Duration::from_secs(seconds);
            let edit = |text: &str| -> Result<()> {
                fs::write(&module, text)?;
                fs::File::open(&module)?.set_modified(stamp)?;
                Ok(())
            };
            edit("fn a() {}")?;
            let initial = read()?;
            fs::write(target.join("generated.rs"), "ignored")?;
            assert_eq!(initial, read()?);
            edit("fn b() {}")?;
            assert_eq!(module.metadata()?.modified()?, stamp);
            assert_ne!(initial, read()?);
        }
        Ok(())
    }

    #[test]
    fn retargeting_between_two_visible_modules_changes_identity() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let src = root.join("src");
        for name in ["a", "b"] {
            let directory = src.join(name);
            fs::create_dir_all(&directory)?;
            fs::write(directory.join("mod.rs"), name)?;
        }
        fs::write(root.join("Cargo.toml"), "[package]")?;
        fs::write(src.join("lib.rs"), "mod selected;")?;
        let read = || {
            fingerprint(
                &root.join("Cargo.toml"),
                &src.join("lib.rs"),
                &root.join("target/fabric"),
            )
        };
        let alias = src.join("selected");
        symlink("a", &alias)?;
        let initial = read()?;
        fs::remove_file(&alias)?;
        symlink("b", &alias)?;
        assert_ne!(initial, read()?);
        Ok(())
    }

    #[test]
    fn external_modules_refresh_the_mod_without_scanning_neighbors() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().join("project");
        let src = root.join("src");
        let outside = temp.path().join("external");
        fs::create_dir_all(&src)?;
        fs::create_dir_all(&outside)?;
        fs::write(root.join("Cargo.toml"), "[package]")?;
        fs::write(src.join("lib.rs"), "mod model;")?;
        symlink(&outside, src.join("model"))?;
        let read = || -> Result<Inputs<'static>> {
            Ok(Inputs {
                library: "demo",
                stamp: fingerprint(
                    &root.join("Cargo.toml"),
                    &src.join("lib.rs"),
                    &root.join("target/fabric"),
                )?,
                uncached: OnceLock::new(),
            })
        };
        let first = read()?;
        fs::write(outside.join("neighbor.rs"), "out of scope")?;
        let next = read()?;
        assert_eq!(first.stamp, next.stamp);
        assert!(first.stamp.incomplete);
        assert_eq!(first.cargo_stamp(), first.cargo_stamp());
        assert_ne!(first.cargo_stamp(), next.cargo_stamp());
        assert_eq!(first.cargo_stamp().len(), 64);
        fs::remove_file(src.join("model"))?;
        fs::create_dir(src.join("model"))?;
        symlink(".", src.join("model/cycle"))?;
        let local = read()?;
        assert!(!local.stamp.incomplete);
        assert_eq!(local.cargo_stamp(), read()?.cargo_stamp());
        Ok(())
    }

    #[test]
    fn redirected_source_root_never_walks_the_external_directory() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().join("project");
        let external = temp.path().join("external");
        fs::create_dir(&root)?;
        fs::create_dir(&external)?;
        fs::write(root.join("Cargo.toml"), "[package]")?;
        fs::write(external.join("lib.rs"), "mod body;")?;
        symlink(&external, root.join("src"))?;
        let read = || {
            fingerprint(
                &root.join("Cargo.toml"),
                &root.join("src/lib.rs"),
                &root.join("target/fabric"),
            )
        };
        let before = read()?;
        assert!(before.incomplete);
        fs::write(external.join("body.rs"), "fn a() {}")?;
        assert_eq!(before, read()?);
        fs::write(external.join("lib.rs"), "mod next;")?;
        assert_ne!(before, read()?);
        Ok(())
    }

    #[test]
    fn individual_external_rust_files_participate_in_both_source_checks() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().join("project");
        let src = root.join("src");
        let file = temp.path().join("outside.rs");
        fs::create_dir_all(&src)?;
        fs::write(root.join("Cargo.toml"), "[package]")?;
        fs::write(src.join("lib.rs"), "mod linked;")?;
        fs::write(&file, "fn a() {}")?;
        symlink(&file, src.join("linked.rs"))?;
        let read = || {
            fingerprint(
                &root.join("Cargo.toml"),
                &src.join("lib.rs"),
                &root.join("target/fabric"),
            )
        };
        let before = read()?;
        assert!(!before.incomplete);
        fs::write(temp.path().join("neighbor.rs"), "ignored")?;
        assert_eq!(before, read()?);
        let original_time = file.metadata()?.modified()?;
        fs::write(&file, "fn b() {}")?;
        fs::File::open(&file)?.set_modified(original_time)?;
        assert_ne!(before, read()?);
        Ok(())
    }

    #[test]
    fn new_output_aliases_never_expand_into_generated_trees() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().join("project");
        let alias = temp.path().join("workspace");
        let src = root.join("src");
        let target = root.join("target/fabric");
        fs::create_dir_all(&src)?;
        fs::create_dir(root.join("target"))?;
        symlink(&root, &alias)?;
        symlink("../target", src.join("parent"))?;
        symlink("../target/fabric/nested", src.join("nested"))?;
        fs::write(root.join("Cargo.toml"), "[package]")?;
        fs::write(src.join("lib.rs"), "")?;
        let read = || {
            fingerprint(
                &alias.join("Cargo.toml"),
                &alias.join("src/lib.rs"),
                &alias.join("target/fabric"),
            )
        };
        let before = read()?;
        fs::create_dir_all(target.join("nested"))?;
        fs::write(target.join("nested/generated.rs"), "excluded")?;
        fs::write(root.join("target/another.rs"), "excluded")?;
        assert_eq!(before, read()?);
        symlink("loop", src.join("loop"))?;
        assert!(read().unwrap_err().to_string().contains("source link"));
        Ok(())
    }
}
