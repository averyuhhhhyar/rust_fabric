//! A work directory and a stable OS lock per cache key. Downloads never
//! run under a cache-wide mutex. Lock files stay put even after a crash.
#[cfg(test)]
mod tests;

use super::digest;
use crate::file_lock::FileLock;
use anyhow::{Context, Result, ensure};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use tempfile::Builder;

pub(super) const AREA: &str = "staging-v1";
const OWNER: &str = ".cargo-fabric-stage-v1";

pub(super) fn directory(path: &Path) -> Result<()> {
    fs::create_dir_all(path)?;
    ensure!(
        path.symlink_metadata()?.is_dir(),
        "expected a cache directory at {}",
        path.display()
    );
    Ok(())
}

pub(super) struct Entry {
    dir: PathBuf,
    _lock: FileLock,
}

impl Entry {
    pub(super) fn acquire(home: &Path, key: &str) -> Result<Self> {
        let parent = home.join(AREA);
        directory(&parent)?;
        let dir = parent.join(digest(key.as_bytes()));
        directory(&dir)?;
        let lock = FileLock::acquire(&dir.join("lock"))?;
        let entry = Self { dir, _lock: lock };
        entry.recover()?;
        Ok(entry)
    }

    // Called only under this entry's lock. The OS releases it if the
    // installer exits during download or extraction. Never remove the lock.
    fn recover(&self) -> Result<()> {
        for child in fs::read_dir(&self.dir)? {
            remove_stage(&child?.path())?;
        }
        Ok(())
    }

    pub(super) fn stage(&self) -> Result<Stage<'_>> {
        let tmp = Builder::new().prefix("partial-").tempdir_in(&self.dir)?;
        fs::write(tmp.path().join(OWNER), b"v1\n")?;
        Ok(Stage {
            _entry: self,
            path: Some(tmp.keep()),
        })
    }
}

// Keep the slot lock alive through cleanup. A published download or installation
// has already been renamed out of the stage before this guard is dropped.
pub(super) struct Stage<'a> {
    _entry: &'a Entry,
    path: Option<PathBuf>,
}

impl Stage<'_> {
    pub(super) fn path(&self) -> &Path {
        self.path.as_deref().expect("live stage")
    }

    #[cfg(test)]
    pub(super) fn keep(mut self) -> PathBuf {
        self.path.take().expect("live stage")
    }
}

impl Drop for Stage<'_> {
    fn drop(&mut self) {
        if let Some(path) = &self.path {
            // A failed payload cleanup is retried by the next lock owner.
            let _ = remove_stage(path);
        }
    }
}

pub(super) fn owned(dir: &Path) -> Result<bool> {
    if !dir
        .file_name()
        .is_some_and(|name| name.as_encoded_bytes().starts_with(b"partial-"))
        || !dir.symlink_metadata()?.is_dir()
    {
        return Ok(false);
    }
    let marker = dir.join(OWNER);
    match marker.symlink_metadata() {
        Ok(m) if m.is_file() && m.len() == 3 => Ok(fs::read(marker)? == b"v1\n"),
        Ok(_) => Ok(false),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

pub(super) fn remove_stage(dir: &Path) -> Result<()> {
    remove_with(dir, |child| {
        if child.file_type()?.is_dir() {
            fs::remove_dir_all(child.path())
        } else {
            fs::remove_file(child.path())
        }
    })
}

// Call only while holding this slot's lock. Never remove the marker until all
// payloads are gone. A crash after unlinking it can leave only an empty,
// unmarked directory, which future passes deliberately skip.
fn remove_with(dir: &Path, mut remove: impl FnMut(fs::DirEntry) -> io::Result<()>) -> Result<()> {
    if !owned(dir)? {
        return Ok(());
    }
    for child in fs::read_dir(dir)? {
        let child = child?;
        if child.file_name() != OWNER {
            remove(child)?;
        }
    }
    fs::remove_file(dir.join(OWNER))?;
    fs::remove_dir(dir)?;
    Ok(())
}

/// Check the paths consumed by the launcher or linker, including legacy
/// installations. Empty files and symlinks to other toolchains are invalid.
pub(super) fn ready(dir: &Path, required: &[&str]) -> Result<bool> {
    use io::ErrorKind::{NotADirectory, NotFound};

    match dir.symlink_metadata() {
        Ok(m) => ensure!(m.is_dir(), "invalid cache entry {}", dir.display()),
        Err(e) if e.kind() == NotFound => return Ok(false),
        Err(e) => return Err(e.into()),
    }
    for name in required {
        let path = dir.join(name);
        match path.symlink_metadata() {
            Ok(m) if m.is_file() && m.len() != 0 => {
                ensure!(
                    path.canonicalize()?.starts_with(dir),
                    "outside managed toolchain: {}",
                    path.display()
                );
            }
            Ok(_) => return Ok(false),
            // A file in place of bin or lib also makes this installation incomplete.
            Err(e) if matches!(e.kind(), NotFound | NotADirectory) => return Ok(false),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(true)
}

/// A repair may replace an incomplete entry between metadata lookup and
/// opening a required file. Retry that miss under the writer lock. Other
/// validation errors still propagate without initiating an installation.
pub(super) fn published(result: Result<bool>) -> Result<bool> {
    result.or_else(|error| match error.downcast_ref::<io::Error>() {
        Some(io) if io.kind() == io::ErrorKind::NotFound => Ok(false),
        _ => Err(error),
    })
}

/// Publish a single complete directory, on the same filesystem. Recheck
/// after locking so multiple cold worktrees share just one extraction.
pub(super) fn publish(
    home: &Path,
    name: &str,
    required: &[&str],
    extract: impl FnOnce(&Path) -> Result<PathBuf>,
) -> Result<PathBuf> {
    publish_checked(home, name, |dir| ready(dir, required), extract)
}

/// Validate both existing and newly assembled content using the same contract.
pub(crate) fn publish_checked(
    home: &Path,
    name: &str,
    validate: impl Fn(&Path) -> Result<bool>,
    extract: impl FnOnce(&Path) -> Result<PathBuf>,
) -> Result<PathBuf> {
    let dest = home.join(name);
    if published(validate(&dest))? {
        return Ok(dest);
    }
    let entry = Entry::acquire(home, name)?;
    if validate(&dest)? {
        return Ok(dest);
    }
    let temp = entry.stage()?;
    let unpack = temp.path().join("payload");
    fs::create_dir(&unpack)?;
    let source = extract(&unpack)?;
    ensure!(
        source.starts_with(&unpack) && validate(&source)?,
        "incomplete {name} archive"
    );
    // Only a failed validation reaches this branch. Retain an incomplete
    // legacy entry for inspection instead of deleting files we didn't create.
    let previous = if dest.try_exists()? {
        let saved = Builder::new().prefix("recovered-").tempdir_in(home)?;
        let path = saved.path().join(name);
        fs::rename(&dest, &path)?;
        let _ = saved.keep();
        eprintln!("Preserved incomplete {name} at {}", path.display());
        Some(path)
    } else {
        None
    };
    if let Err(error) = fs::rename(&source, &dest) {
        if let Some(backup) = previous {
            fs::rename(&backup, &dest)
                .with_context(|| format!("restoring previous copy from {}", backup.display()))?;
        }
        return Err(error).with_context(|| format!("publishing {name}"));
    }
    Ok(dest)
}

/// Archive extraction is confined to a fresh scratch directory. Verify
/// links again relative to the subtree that will actually be moved. Temurin
/// ships many legal notices as relative links between JDK modules.
pub(super) fn single_root(unpack: &Path) -> Result<PathBuf> {
    let mut files = fs::read_dir(unpack)?;
    let root = files.next().context("empty toolchain archive")??;
    ensure!(
        root.file_type()?.is_dir() && files.next().is_none(),
        "expected one toolchain directory"
    );
    let root = root.path();
    let mut stack = vec![root.clone()];
    while let Some(parent) = stack.pop() {
        for child in fs::read_dir(parent)? {
            let child = child?;
            let kind = child.file_type()?;
            if kind.is_dir() {
                stack.push(child.path());
            } else if kind.is_symlink() {
                let path = child.path();
                ensure!(
                    fs::read_link(&path)?.is_relative() && path.canonicalize()?.starts_with(&root),
                    "invalid toolchain link {}",
                    path.display()
                );
            } else {
                ensure!(
                    kind.is_file(),
                    "unexpected toolchain entry {}",
                    child.path().display()
                );
            }
        }
    }
    Ok(root)
}
