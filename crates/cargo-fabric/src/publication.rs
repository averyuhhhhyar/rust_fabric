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

#[derive(Default)]
pub(crate) struct Pending(Vec<(PathBuf, NamedTempFile)>);

impl Pending {
    #[cfg(test)]
    pub(crate) fn staged_count(&self) -> usize {
        self.0.len()
    }

    pub(crate) fn write(&mut self, path: &Path, bytes: &[u8]) -> Result<()> {
        if let Some(file) = fabric_codegen::stage_if_changed(path, bytes)? {
            self.push(path, file);
        }
        Ok(())
    }

    pub(crate) fn push(&mut self, path: &Path, file: NamedTempFile) {
        self.0.push((path.to_owned(), file));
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
        for (path, file) in self.0 {
            file.persist(&path)
                .with_context(|| format!("publishing {}", path.display()))?;
        }
        Ok(())
    }
}
