//! Hold changed outputs until all encoding and validation succeeds. The caller
//! holds the variant lock and queues the receipt last. Renames are atomic per
//! file. If interrupted between them, the old receipt cannot bless a new payload.
use crate::file_lock::FileLock;
use anyhow::{Context, Result, ensure};
use std::{
    io,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

fn lock_path(output: &Path) -> Result<PathBuf> {
    let locks = output
        .parent()
        .context("missing artifact directory")?
        .join(".locks");
    let mut name = output
        .file_name()
        .context("missing artifact name")?
        .to_owned();
    name.push(".lock");
    let token = locks.join(name);
    // Never block opening a special file or lock an unrelated inode by link.
    for (path, directory) in [(&locks, true), (&token, false)] {
        match path.symlink_metadata() {
            Ok(meta) => ensure!(
                if directory {
                    meta.is_dir()
                } else {
                    meta.is_file()
                },
                "invalid publication lock path {}",
                path.display()
            ),
            Err(error) if error.kind() == io::ErrorKind::NotFound => break,
            Err(error) => return Err(error.into()),
        }
    }
    Ok(token)
}

pub(crate) fn lock(output: &Path) -> Result<FileLock> {
    let token = lock_path(output)?;
    std::fs::create_dir_all(token.parent().context("missing lock directory")?)?;
    Ok(FileLock::acquire(&token)?)
}

/// Copied artifacts and legacy exports may have no lock or be read-only.
/// If a first publisher appears during that read, retry under its lock.
pub(crate) fn read<T>(output: &Path, snapshot: impl Fn() -> Result<T>) -> Result<T> {
    let token = lock_path(output)?;
    if let Some(_reader) = FileLock::shared_existing(&token)? {
        return snapshot();
    }
    let result = snapshot();
    if let Some(_reader) = FileLock::shared_existing(&token)? {
        drop(result);
        return snapshot();
    }
    result
}

enum Output {
    Private(NamedTempFile),
    Jar(NamedTempFile),
}

#[cfg(unix)]
fn replacement_mode(mode: u32, old: (u32, u32), new: (u32, u32)) -> u32 {
    // Renames use the staged inode's owner and group. A different identity
    // must not inherit permissions meant for another owner or group.
    if old == new { mode & 0o644 } else { 0o600 }
}

#[cfg(unix)]
fn prepare_jar(path: &Path, file: &std::fs::File) -> Result<()> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    // Sample as late as possible under the publication lock. Never follow a
    // symlink or chmod the destination, which another writer might replace.
    let mode = match path.symlink_metadata() {
        Ok(old) if old.is_symlink() => 0o600,
        Ok(old) => {
            ensure!(old.is_file(), "expected file output at {}", path.display());
            let new = file.metadata()?;
            replacement_mode(old.mode(), (old.uid(), old.gid()), (new.uid(), new.gid()))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => 0o644,
        Err(e) => return Err(e.into()),
    };
    file.set_permissions(std::fs::Permissions::from_mode(mode))?;
    Ok(())
}

#[derive(Default)]
pub(crate) struct Pending(Vec<(PathBuf, Output)>);

impl Pending {
    #[cfg(test)]
    pub(crate) fn staged_count(&self) -> usize {
        self.0.len()
    }

    pub(crate) fn write(&mut self, path: &Path, bytes: &[u8]) -> Result<()> {
        if let Some(file) = fabric_codegen::stage_if_changed(path, bytes)? {
            self.0.push((path.to_owned(), Output::Private(file)));
        }
        Ok(())
    }

    pub(crate) fn push_jar(&mut self, path: &Path, file: NamedTempFile) {
        self.0.push((path.to_owned(), Output::Jar(file)));
    }

    pub(crate) fn commit(self) -> Result<()> {
        for (path, _) in &self.0 {
            match path.symlink_metadata() {
                Ok(m) => ensure!(
                    m.is_file() || m.is_symlink(),
                    "expected file output at {}",
                    path.display()
                ),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
        }
        for (path, output) in self.0 {
            let file = match output {
                Output::Private(file) => file,
                Output::Jar(file) => {
                    #[cfg(unix)]
                    prepare_jar(&path, file.as_file())?;
                    file
                }
            };
            file.persist(&path)
                .with_context(|| format!("publishing {}", path.display()))?;
        }
        Ok(())
    }
}

#[cfg(all(test, unix))]
#[test]
fn jar_modes_never_grant_unrelated_access() {
    let owner = (10, 20);
    assert_eq!(replacement_mode(0o7777, owner, owner), 0o644);
    assert_eq!(replacement_mode(0o7600, owner, owner), 0o600);
    assert_eq!(replacement_mode(0o644, owner, (11, 20)), 0o600);
    assert_eq!(replacement_mode(0o644, owner, (10, 21)), 0o600);
}
