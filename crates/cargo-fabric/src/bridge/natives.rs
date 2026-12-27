//! Keep native content hashes out of javac inputs. The generated bridge pins
//! the paths, and each platform's digest travels with its native library.
use crate::native::Library;
use anyhow::{Context, Result, ensure};
use cafebabe::{
    ClassFile,
    constant_pool::{ConstantPoolItem, LiteralConstant},
};
use data_encoding::HEXLOWER;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::Read,
};
use zip::{ZipArchive, read::ZipFile};

const PREFIX: &str = "META-INF/rust-fabric/";

// Repacking can add directory records before or after the actual files.
// Check their contents now and their names once we know the resource list.
pub(super) fn is_resource_directory(entry: &mut ZipFile<'_, File>) -> Result<bool> {
    let name = entry.name_raw();
    if !name.starts_with(b"natives/") && !name.starts_with(PREFIX.as_bytes()) {
        return Ok(false);
    }
    ensure!(!entry.is_symlink(), "unexpected native resource link");
    if !name.ends_with(b"/") {
        return Ok(false);
    }
    // Java writers may omit mode bits. Where present, require S_IFDIR.
    ensure!(
        entry
            .unix_mode()
            .is_none_or(|mode| mode & 0o170_000 == 0o040_000)
            && entry.size() == 0
            && entry.read(&mut [0])? == 0,
        "expected an empty native resource directory"
    );
    Ok(true)
}

pub(super) fn library_path(lib: &Library) -> String {
    format!("natives/{}/{}", lib.platform, lib.filename())
}

pub(super) fn checksum_path(lib: &Library) -> String {
    format!("{PREFIX}{}/{}.sha256", lib.metadata.id, lib.platform)
}

#[derive(Default)]
pub(super) struct Resources {
    libraries: BTreeSet<String>,
    pub checksums: BTreeMap<String, [u8; 32]>,
}

impl Resources {
    pub fn add(&mut self, lib: &Library) -> Result<()> {
        let name = checksum_path(lib);
        ensure!(
            !self.checksums.contains_key(&name),
            "duplicate native for {}",
            lib.platform
        );
        self.libraries.insert(library_path(lib));
        self.checksums
            .insert(name, Sha256::digest(&lib.bytes).into());
        Ok(())
    }

    /// During assembly the checksums are the bytes we publish. On inspection
    /// verify each on-disk digest against its own binary, including non-hosts.
    pub fn check<'a>(
        &self,
        class: &'a ClassFile<'a>,
        archive: Option<&mut ZipArchive<File>>,
    ) -> Result<()> {
        let mut libraries = BTreeSet::new();
        let mut checksums = BTreeSet::new();
        let mut embedded = BTreeSet::new();
        for item in class.constantpool_iter() {
            if let ConstantPoolItem::LiteralConstant(LiteralConstant::String(value)) = item {
                if let Some(name) = value.strip_prefix('/') {
                    if name.starts_with("natives/") {
                        libraries.insert(name.to_owned());
                    } else if name.starts_with(PREFIX) {
                        checksums.insert(name.to_owned());
                    }
                } else if value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit()) {
                    embedded.insert(value.into_owned());
                }
            }
        }
        ensure!(
            libraries == self.libraries,
            "native resource list disagrees with the Java bridge"
        );
        if let Some(jar) = archive {
            let mut count = 0;
            for name in jar.file_names_raw() {
                let digest = name.starts_with(PREFIX.as_bytes());
                if name.ends_with(b"/") && (digest || name.starts_with(b"natives/")) {
                    ensure!(
                        self.libraries
                            .iter()
                            .chain(&checksums)
                            .any(|path| path.as_bytes().starts_with(name)),
                        "unexpected native resource directory"
                    );
                } else if digest {
                    count += 1;
                }
            }
            // Older packaged mods pinned hashes in NativeBridge.class. A new
            // bridge with missing resources must never fall back to this path.
            if checksums.is_empty() && count == 0 {
                let expected = self
                    .checksums
                    .values()
                    .map(|sha| HEXLOWER.encode(sha))
                    .collect();
                ensure!(embedded == expected, "embedded native digest mismatch");
                return Ok(());
            }
            ensure!(
                count == self.checksums.len(),
                "wrong native checksum resource count"
            );
            for (name, expected) in &self.checksums {
                let mut bytes = Vec::with_capacity(33);
                jar.by_name(name)?
                    .take(33)
                    .read_to_end(&mut bytes)
                    .with_context(|| format!("reading native checksum {name}"))?;
                ensure!(
                    bytes.as_slice() == expected,
                    "native digest mismatch for {name}"
                );
            }
        }
        ensure!(
            embedded.is_empty() && checksums.iter().eq(self.checksums.keys()),
            "native checksum list disagrees with the Java bridge"
        );
        Ok(())
    }
}
