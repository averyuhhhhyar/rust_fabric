//! Validate selected managed compiler and runtime files, including installs
//! made before receipts existed. Only the versioned pins authorize contents.
//! TODO: derive and verify Windows and macOS native selections from their
//! pinned archives. File identity here relies on Linux inode change times.
#[cfg(test)]
mod tests;

use super::{Tools, digest, file_hash, staging};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::{collections::BTreeMap, fs, os::unix::fs::MetadataExt, path::Path};

const PINS: &str = include_str!("../../../../versions/26.4.1-jdk-linux-x86_64.json");

const REQUIRED: &[&str] = &[
    "bin/java",
    "bin/javac",
    "lib/ct.sym",
    "lib/jrt-fs.jar",
    "lib/jvm.cfg",
    "lib/libjava.so",
    "lib/libjimage.so",
    "lib/libjli.so",
    "lib/libmanagement.so",
    "lib/libmanagement_ext.so",
    "lib/libnet.so",
    "lib/libnio.so",
    "lib/libverify.so",
    "lib/libzip.so",
    "lib/modules",
    "lib/server/classes.jsa",
    "lib/server/classes_coh.jsa",
    "lib/server/classes_nocoops.jsa",
    "lib/server/classes_nocoops_coh.jsa",
    "lib/server/libjvm.so",
];

#[derive(Deserialize)]
pub(super) struct Inputs {
    archive: String,
    inputs: BTreeMap<String, String>,
}

impl Inputs {
    pub(super) fn pinned(archive: &str) -> Result<Self> {
        let pins: Self = serde_json::from_str(PINS)?;
        ensure!(
            archive == pins.archive && pins.complete(),
            "update managed JDK inputs with scripts/verify-jdk-inputs.py"
        );
        Ok(pins)
    }

    fn complete(&self) -> bool {
        self.inputs.len() == REQUIRED.len()
            && REQUIRED.iter().all(|&name| {
                self.inputs.get(name).is_some_and(|pin| {
                    pin.len() == 64
                        && pin
                            .bytes()
                            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                })
            })
    }

    // The private cache is trusted local storage. Receipts optimize normal
    // changes, including a replacement that restores the modification time.
    // They are never used by 'cache verify' or to approve a download.
    fn stamp(&self, dir: &Path) -> Result<String> {
        let mut identities = Vec::with_capacity(self.inputs.len());
        for name in self.inputs.keys() {
            let meta = dir.join(name).symlink_metadata()?;
            identities.push((
                meta.dev(),
                meta.ino(),
                meta.size(),
                meta.ctime(),
                meta.ctime_nsec(),
                meta.mtime(),
                meta.mtime_nsec(),
            ));
        }
        Ok(digest(&serde_json::to_vec(&(
            &self.archive,
            &self.inputs,
            identities,
        ))?))
    }

    pub(super) fn matches(&self, dir: &Path, cache: Option<&Path>) -> Result<bool> {
        self.check(dir, cache, file_hash)
    }

    fn check(
        &self,
        dir: &Path,
        cache: Option<&Path>,
        hash: impl Fn(&Path) -> Result<String>,
    ) -> Result<bool> {
        let names = self.inputs.keys().map(String::as_str).collect::<Vec<_>>();
        if !staging::ready(dir, &names)? {
            return Ok(false);
        }
        let stamp = self.stamp(dir)?;
        let receipt = cache
            .map(|root| root.join(format!(".jdk-{}.verified-v1", self.archive)))
            .filter(|path| match path.symlink_metadata() {
                Ok(meta) => {
                    meta.is_file()
                        && meta.nlink() == 1
                        && meta.mode() & 0o022 == 0
                        && dir
                            .symlink_metadata()
                            .is_ok_and(|root| root.uid() == meta.uid())
                }
                Err(e) => e.kind() == std::io::ErrorKind::NotFound,
            });
        let unchanged = receipt.as_ref().is_some_and(|path| {
            path.symlink_metadata()
                .is_ok_and(|m| m.len() == stamp.len() as u64)
                && fs::read(path).is_ok_and(|value| value == stamp.as_bytes())
        });
        for (name, expected) in &self.inputs {
            if unchanged && !name.starts_with("bin/") {
                continue;
            }
            let path = dir.join(name);
            if name.starts_with("bin/") && path.symlink_metadata()?.mode() & 0o111 == 0 {
                return Ok(false);
            }
            if hash(&path)? != *expected {
                return Ok(false);
            }
        }
        // A cached library can be replaced while the launchers are read.
        // Reject this attempt instead of acknowledging mismatched inputs.
        ensure!(
            self.stamp(dir)? == stamp,
            "managed JDK changed during verification"
        );
        if !unchanged && let Some(path) = receipt {
            // A read-only verified installation is still usable offline.
            let _ = fabric_codegen::write_if_changed(&path, stamp.as_bytes());
        }
        Ok(true)
    }
}

pub(super) fn verify(tools: &Tools) -> Result<bool> {
    let pin = tools.jdk_pin()?;
    let dir = tools.root.join(format!("jdk-{}", &pin[..16]));
    match dir.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error.into()),
        Ok(_) => {}
    };
    ensure!(
        Inputs::pinned(pin)?.matches(&dir, None)?,
        "invalid managed JDK inputs at {}",
        dir.display()
    );
    Ok(true)
}
