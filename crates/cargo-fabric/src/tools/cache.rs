//! Read-only inventory and opt-in cleanup for this tool's managed cache.
//! Completed downloads may belong to another workspace, feature or target.
//! Only interrupted transactions can be removed without knowing those users.
use super::{Tools, file_hash, staging};
use crate::file_lock::FileLock;
use anyhow::{Context, Result, ensure};
use clap::Subcommand;
use std::{
    fs::{self, TryLockError},
    io,
    path::{Path, PathBuf},
};

#[derive(Subcommand)]
pub enum CacheAction {
    /// Count cached downloads and report logical bytes by category.
    Status,
    /// Check published downloads and supported managed inputs without fetching anything.
    Verify,
    /// Remove abandoned download and installation work, keeping all published entries.
    Clean {
        /// Report reclaimable bytes without removing files.
        #[arg(long)]
        dry_run: bool,
    },
}

fn dir_if_present(dir: &Path) -> Result<Option<fs::ReadDir>> {
    match dir.symlink_metadata() {
        Ok(m) => ensure!(m.is_dir(), "invalid cache directory {}", dir.display()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    }
    Ok(Some(fs::read_dir(dir)?))
}

fn slots(parent: &Path) -> Result<Vec<(String, PathBuf)>> {
    let mut dirs = vec![];
    for entry in dir_if_present(parent)?.into_iter().flatten() {
        let entry = entry?;
        let Ok(key) = entry.file_name().into_string() else {
            continue;
        };
        if key.len() == 64
            && key
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            ensure!(entry.file_type()?.is_dir(), "invalid cache slot {key}");
            dirs.push((key, entry.path()));
        }
    }
    dirs.sort_unstable();
    Ok(dirs)
}

#[derive(Default, Debug, PartialEq)]
struct Usage {
    count: u64,
    bytes: u64,
}

impl Usage {
    fn add(&mut self, dir: &Path) -> Result<()> {
        let mut work = vec![dir.to_owned()];
        while let Some(path) = work.pop() {
            for entry in fs::read_dir(path)? {
                let entry = entry?;
                let meta = entry.metadata()?;
                if meta.is_dir() {
                    work.push(entry.path());
                } else if meta.is_file() {
                    self.bytes += meta.len();
                }
            }
        }
        self.count += 1;
        Ok(())
    }
}

fn downloads(root: &Path, verify: bool) -> Result<Usage> {
    let mut usage = Usage::default();
    let mut invalid = Vec::new();
    for (key, path) in slots(&root.join("downloads"))? {
        for entry in fs::read_dir(&path)? {
            let entry = entry?;
            let name = entry.file_name();
            if name == "download.lock" || name.as_encoded_bytes().starts_with(b".") {
                continue;
            }
            let meta = entry.metadata()?;
            if !meta.is_file() || verify && file_hash(&entry.path())? != key {
                invalid.push(entry.path());
                continue;
            }
            usage.count += 1;
            usage.bytes += meta.len();
        }
    }
    ensure!(invalid.is_empty(), "invalid cached downloads: {invalid:?}");
    Ok(usage)
}

#[derive(Default)]
struct Cleanup {
    busy: usize,
    abandoned: Usage,
}

fn cleanup(root: &Path, remove: bool) -> Result<Cleanup> {
    let mut summary = Cleanup::default();
    for (_, path) in slots(&root.join(staging::AREA))? {
        let token = path.join("lock");
        let meta = match token.symlink_metadata() {
            Ok(meta) => meta,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e.into()),
        };
        if !meta.is_file() {
            continue;
        }
        let _slot = match FileLock::try_existing(&token) {
            Ok(lock) => lock,
            Err(TryLockError::WouldBlock) => {
                summary.busy += 1;
                continue;
            }
            Err(TryLockError::Error(e)) => return Err(e.into()),
        };
        for child in fs::read_dir(&path)? {
            let dir = child?.path();
            if staging::owned(&dir)? {
                summary.abandoned.add(&dir)?;
                if remove {
                    staging::remove_stage(&dir)
                        .with_context(|| format!("cleaning {}", dir.display()))?;
                }
            }
        }
    }
    Ok(summary)
}

impl Tools {
    pub fn cache(&self, action: CacheAction) -> Result<()> {
        println!("Cache {}", self.root.display());
        if matches!(action, CacheAction::Status | CacheAction::Verify) {
            let verify = matches!(action, CacheAction::Verify);
            let data = downloads(&self.root, verify)?;
            let label = if verify { "Verified" } else { "Published" };
            println!("{label} {} downloads, {} bytes", data.count, data.bytes);
            if verify {
                #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
                if super::jdk::verify(self)? {
                    println!("Verified selected managed JDK compiler and runtime inputs");
                }
                if super::gradle::verify(self)? {
                    println!("Verified selected managed Gradle launch inputs");
                }
                if crate::loom::inputs::verify(&self.root)? {
                    println!("Verified shared Fabric and Minecraft binding inputs");
                }
                return Ok(());
            }
            let mut tools = Usage::default();
            let mut linkers = Usage::default();
            let mut bindings = Usage::default();
            for entry in fs::read_dir(&self.root)? {
                let entry = entry?;
                if !entry.file_type()?.is_dir() {
                    continue;
                }
                let name = entry.file_name();
                let name = name.as_encoded_bytes();
                if name.starts_with(b"jdk-") || name.starts_with(b"gradle-") {
                    tools.add(&entry.path())?;
                } else if name.starts_with(b"link-") {
                    linkers.add(&entry.path())?;
                } else if name.starts_with(b"bindings-v1-") {
                    bindings.add(&entry.path())?;
                }
            }
            println!(
                "Published {} binding input sets, {} bytes",
                bindings.count, bindings.bytes
            );
            println!(
                "Installed {} toolchains, {} bytes",
                tools.count, tools.bytes
            );
            println!(
                "Installed {} linker directories, {} bytes",
                linkers.count, linkers.bytes
            );
        }
        let remove = matches!(action, CacheAction::Clean { dry_run: false });
        let summary = cleanup(&self.root, remove)?;
        let label = if remove { "Removed" } else { "Reclaimable" };
        println!(
            "{label} {} interrupted operations, {} bytes. Skipped {} active slots.",
            summary.abandoned.count, summary.abandoned.bytes, summary.busy
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests;
