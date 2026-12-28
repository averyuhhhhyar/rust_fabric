// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! FileSystemSnapshotDatabase. A snapshot ID belongs to the snapfs: scheme.
//! IDs refer to folders or ZIP members under an explicitly opened database.
//! Snapshots own their readers and can outlive the database independently.
mod bridge;
pub(crate) use bridge::{MAX_PATH, write_info};
mod chunk;
mod date;
mod folder;
mod storage;

use cap_std::{ambient_authority, fs::Dir};
use chunk::ChunkStore;
pub use date::SnapshotDate;
use folder::{Folder, valid_component};
use std::{
    io,
    path::{Component, Path, PathBuf},
};

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SnapshotInfo {
    /// The decoded scheme-specific identifier, relative to the database.
    pub id: String,
    pub date: SnapshotDate,
}

pub struct FileSystemSnapshotDatabase {
    root: PathBuf,
    directory: Dir,
}

pub struct Snapshot {
    info: SnapshotInfo,
    root: Folder,
    chunks: Option<ChunkStore>,
}

impl Snapshot {
    pub fn info(&self) -> &SnapshotInfo {
        &self.info
    }

    /// Read one uncompressed named NBT root. Missing chunks return None,
    /// while broken containers or unsupported formats return an I/O error.
    pub fn chunk_nbt(&mut self, x: i32, z: i32) -> io::Result<Option<Vec<u8>>> {
        let store = match &self.chunks {
            Some(store) => store,
            None => self.chunks.insert(ChunkStore::find(&self.root)?),
        };
        store.chunk_nbt(&mut self.root, x, z)
    }
}

/// Normalize before walking. No component may escape the database root,
/// including via an absolute path, drive prefix or an archive member.
fn components(id: &str) -> Option<Vec<&str>> {
    let mut path = Vec::new();
    for part in Path::new(id).components() {
        match part {
            Component::ParentDir => {
                path.pop()?;
            }
            Component::CurDir => {}
            Component::Normal(value) => {
                let name = value.to_str()?;
                if !valid_component(name) {
                    return None;
                }
                path.push(name);
            }
            _ => return None,
        }
    }
    (!path.is_empty()).then_some(path)
}

impl FileSystemSnapshotDatabase {
    /// The caller selects the database root. Snapshot names are always
    /// relative to this directory and convey no extra filesystem authority.
    pub fn new(path: impl AsRef<Path>) -> io::Result<Self> {
        let root = path.as_ref().canonicalize()?;
        let directory = Dir::open_ambient_dir(&root, ambient_authority())?;
        Ok(Self { root, directory })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn folder(&self, parts: &[&str]) -> io::Result<Option<Folder>> {
        let mut folder = Folder::new(self.directory.try_clone()?);
        for name in parts {
            let Some(nested) = folder.descend(name)? else {
                return Ok(None);
            };
            folder = nested;
        }
        Ok(Some(folder))
    }

    /// Legacy IDs are local names, never nested archive IDs. Scope ZIP
    /// records to the selected world and ignore unrelated DIM* folders.
    pub(crate) fn legacy_snapshot(&self, id: &str, world: &str) -> io::Result<Option<Snapshot>> {
        if !valid_component(world) || world.contains(':') || id.len() > MAX_PATH || id.contains(':')
        {
            return Ok(None);
        }
        let mut dir = self.directory.try_clone()?;
        let mut names = id.split('/').peekable();
        while let Some(name) = names.next() {
            if !valid_component(name) {
                return Ok(None);
            }
            let metadata = match dir.symlink_metadata(name) {
                Ok(meta) => meta,
                Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
                Err(error) => return Err(error),
            };
            if names.peek().is_some() {
                if !metadata.is_dir() {
                    return Ok(None);
                }
                dir = dir.open_dir(name)?;
                continue;
            }
            let modified = metadata.modified()?.into_std();
            let root = if metadata.is_dir() {
                let child = dir.open_dir(name)?;
                if !child
                    .symlink_metadata("level.dat")
                    .is_ok_and(|m| m.is_file())
                {
                    return Ok(None);
                }
                Folder::legacy_directory(child)
            } else if metadata.is_file() && name.to_ascii_lowercase().ends_with(".zip") {
                let file = dir.open(name)?.into_std();
                let Some(zip) = Folder::legacy_archive(file, world, modified)? else {
                    return Ok(None);
                };
                zip
            } else {
                return Ok(None);
            };
            let store = if root.is_dir("region") {
                ChunkStore::Region("region/".into())
            } else {
                ChunkStore::Legacy
            };
            let info = SnapshotInfo {
                id: id.to_owned(),
                date: SnapshotDate::Modified(modified),
            };
            return Ok(Some(Snapshot {
                info,
                root,
                chunks: Some(store),
            }));
        }
        Ok(None)
    }

    pub fn get_snapshot(&self, id: &str) -> io::Result<Option<Snapshot>> {
        let Some(parts) = components(id) else {
            return Ok(None);
        };
        let Some(mut root) = self.folder(&parts)? else {
            return Ok(None);
        };
        let date = match parts.iter().rev().find_map(|name| date::from_name(name)) {
            Some(date) => date,
            None => root.modified()?,
        };
        let info = SnapshotInfo {
            id: parts.join(std::path::MAIN_SEPARATOR_STR),
            date,
        };
        Ok(Some(Snapshot {
            root,
            info,
            chunks: None,
        }))
    }

    pub fn get_snapshot_infos(&self, world_name: &str) -> io::Result<Vec<SnapshotInfo>> {
        let mut output = Vec::new();
        self.visit_snapshot_infos(world_name, &mut |info| {
            output.push(info);
            Ok(())
        })?;
        Ok(output)
    }

    fn visit_snapshot_infos(
        &self,
        world_name: &str,
        visit: &mut impl FnMut(SnapshotInfo) -> io::Result<()>,
    ) -> io::Result<()> {
        if !valid_component(world_name) {
            return Ok(());
        }
        let root = Folder::new(self.directory.try_clone()?);
        for name in root.entries()? {
            if Self::world_entry(&root, &name, world_name) {
                self.append(&name, visit)?;
            } else if name == world_name && root.is_dir(&name) {
                if let Some(world) = self.folder(&[&name])? {
                    for child in world.entries()? {
                        self.timestamped(&[&name, &child], world_name, visit)?;
                    }
                }
            } else {
                self.timestamped(&[&name], world_name, visit)?;
            }
        }
        Ok(())
    }

    fn world_entry(root: &Folder, name: &str, world: &str) -> bool {
        if name == world {
            return root.is_file(&format!("{world}/level.dat"));
        }
        name.strip_prefix(world)
            .is_some_and(|suffix| suffix.starts_with('.') && suffix.ends_with(".zip"))
            && root.is_file(name)
    }

    fn timestamped(
        &self,
        parts: &[&str],
        world: &str,
        out: &mut impl FnMut(SnapshotInfo) -> io::Result<()>,
    ) -> io::Result<()> {
        if parts
            .last()
            .and_then(|name| date::from_name(name))
            .is_none()
        {
            return Ok(());
        }
        let Some(root) = self.folder(parts)? else {
            return Ok(());
        };
        for name in root.entries()? {
            if Self::world_entry(&root, &name, world) {
                self.append(&format!("{}/{name}", parts.join("/")), out)?;
            }
        }
        Ok(())
    }

    fn append(
        &self,
        id: &str,
        out: &mut impl FnMut(SnapshotInfo) -> io::Result<()>,
    ) -> io::Result<()> {
        if let Some(snapshot) = self.get_snapshot(id)? {
            out(snapshot.info)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
