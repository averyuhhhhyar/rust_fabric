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
};

pub(super) struct Inputs<'a> {
    library: &'a str,
    pub stamp: String,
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
            stamp: fingerprint(
                project.package.manifest_path.as_std_path(),
                lib.src_path.as_std_path(),
                &project.target,
            )?,
        })
    }

    /// Cargo releases its output lock before we can read the library. Two
    /// workspaces can share that path even if their package IDs are distinct.
    fn lock_path(&self, target: &Path, platform: &str) -> PathBuf {
        // A shared cache can reside on a case-insensitive volume.
        let name = self.library.replace('-', "_").to_lowercase();
        let key = tools::digest(name.as_bytes());
        target.join(".locks").join(format!("{platform}-{key}.lock"))
    }

    pub fn lock(&self, target: &Path, platform: &str) -> Result<FileLock> {
        fs::create_dir_all(target.join(".locks"))?;
        Ok(FileLock::acquire(&self.lock_path(target, platform))?)
    }
}

fn fingerprint(manifest: &Path, lib: &Path, target: &Path) -> Result<String> {
    let root = manifest
        .parent()
        .context("missing package root")?
        .canonicalize()?;
    let dir = lib
        .parent()
        .context("missing library directory")?
        .canonicalize()?;
    let mut files = BTreeSet::from([manifest.to_owned(), lib.to_owned()]);
    // Only recurse into the library's source directory. A custom lib.rs can
    // live beside Cargo.toml or outside the package altogether.
    if dir.starts_with(&root) {
        // Normalize the output path too, in case Cargo resolved the project
        // through a symlink. The directory may not exist on the first build.
        let target = target.canonicalize().unwrap_or_else(|_| target.to_owned());
        collect(&dir, &target, dir != root, &mut files)?;
    }
    let mut sha = Sha256::new();
    sha.update(b"rust-fabric/mod-source/v1");
    for path in files {
        // Include the absolute identity for env!("CARGO_MANIFEST_DIR") across
        // checkouts. No path or stamp is added to the published ABI or JAR.
        let name = path.as_os_str().as_encoded_bytes();
        sha.update((name.len() as u64).to_le_bytes());
        sha.update(name);
        sha.update(tools::file_hash(&path).with_context(|| format!("reading {}", path.display()))?);
    }
    Ok(HEXLOWER.encode(&sha.finalize()))
}

fn collect(
    dir: &Path,
    target: &Path,
    recursive: bool,
    files: &mut BTreeSet<PathBuf>,
) -> Result<()> {
    let mut dirs = vec![(dir.to_owned(), recursive)];
    while let Some((dir, recurse)) = dirs.pop() {
        for entry in fs::read_dir(&dir).with_context(|| format!("listing {}", dir.display()))? {
            let entry = entry?;
            let path = entry.path();
            let kind = entry.file_type()?;
            if kind.is_dir() && (recurse || entry.file_name() == "src") && path != target {
                dirs.push((path, true));
            } else if path.extension().is_some_and(|ext| ext == "rs")
                && (kind.is_file() || (kind.is_symlink() && path.is_file()))
            {
                files.insert(path);
            }
        }
    }
    Ok(())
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
            stamp: String::new(),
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
            fs::File::options()
                .write(true)
                .open(&source)?
                .set_modified(SystemTime::UNIX_EPOCH)?;
            assert_eq!(initial, read()?);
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
