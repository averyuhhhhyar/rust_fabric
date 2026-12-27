//! Hold changed outputs until all encoding and validation succeeds. The caller
//! holds the variant lock and queues the receipt last. Renames are atomic per
//! file. If interrupted between them, the old receipt cannot bless a new JAR.
use anyhow::{Context, Result, ensure};
use std::{
    io,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

#[derive(Default)]
pub(super) struct Pending(Vec<(PathBuf, NamedTempFile)>);

impl Pending {
    pub(super) fn write(&mut self, path: &Path, bytes: &[u8]) -> Result<()> {
        if let Some(file) = fabric_codegen::stage_if_changed(path, bytes)? {
            self.push(path, file);
        }
        Ok(())
    }

    pub(super) fn push(&mut self, path: &Path, file: NamedTempFile) {
        self.0.push((path.to_owned(), file));
    }

    pub(super) fn commit(self) -> Result<()> {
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

#[cfg(test)]
mod tests;
