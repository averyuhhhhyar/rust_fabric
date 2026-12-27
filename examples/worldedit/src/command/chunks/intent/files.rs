// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every name is relative to a pinned directory, one component at a
//! time. Never open an existing file for write. Even a link substituted
//! at commit cannot redirect writes into the referenced inode.
use super::{REQUEST, SECRET, require};
use rustix::fs::{AtFlags, Mode, OFlags, RenameFlags, openat, renameat_with, statat, unlinkat};
use std::{
    fs::{File, Metadata},
    io::{Error, Read, Result, Write},
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Component, Path},
};

pub(super) struct Dir(File, std::path::PathBuf);
pub(super) const STAGE: &str = ".delete_chunks.new";
pub(super) struct Lock<'a>(&'a File);
impl Drop for Lock<'_> {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Stamp([u64; 5]);

impl Stamp {
    fn new(meta: Metadata) -> Result<Self> {
        require(
            meta.is_file() && meta.nlink() == 1,
            "expected a regular file with one link",
        )?;
        Ok(Self([
            meta.dev(),
            meta.ino(),
            meta.len(),
            meta.mtime() as u64,
            meta.mtime_nsec() as u64,
        ]))
    }
}

pub(super) fn hex(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

const READ: OFlags = OFlags::RDONLY
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC)
    .union(OFlags::NONBLOCK);

impl Dir {
    pub(super) fn absolute(path: &Path) -> Result<Self> {
        let root = Self(File::open("/")?, "/".into());
        root.child(path.strip_prefix("/").map_err(Error::other)?)
    }

    pub(super) fn child(&self, path: &Path) -> Result<Self> {
        require(!path.as_os_str().is_empty(), "empty directory path")?;
        let mut dir = self.0.try_clone()?;
        for segment in path.components() {
            let Component::Normal(name) = segment else {
                return Err(Error::other("invalid directory component"));
            };
            dir = openat(&dir, name, READ | OFlags::DIRECTORY, Mode::empty())?.into();
        }
        Ok(Self(dir, self.1.join(path)))
    }

    pub(super) fn copy_handle(&self) -> Result<Self> {
        Ok(Self(self.0.try_clone()?, self.1.clone()))
    }

    fn check_path(&self) -> Result<()> {
        let current = Self::absolute(&self.1)?;
        require(
            current.identity()? == self.identity()?,
            "storage directory changed",
        )
    }

    pub(super) fn config(path: &Path) -> Result<Self> {
        Self::absolute(&std::path::absolute(path)?)?.child(Path::new("worldedit"))
    }

    pub(super) fn identity(&self) -> Result<[u64; 2]> {
        let m = self.0.metadata()?;
        Ok([m.dev(), m.ino()])
    }

    pub(super) fn lock(&self) -> Result<Lock<'_>> {
        self.0.try_lock().map_err(Error::other)?;
        Ok(Lock(&self.0))
    }

    pub(super) fn exists(&self, name: &str) -> Result<bool> {
        match statat(&self.0, name, AtFlags::SYMLINK_NOFOLLOW) {
            Ok(_) => Ok(true),
            Err(e) if e == rustix::io::Errno::NOENT => Ok(false),
            Err(e) => Err(e.into()),
        }
    }

    pub(super) fn open(&self, name: &str) -> Result<(File, Stamp)> {
        let initial = statat(&self.0, name, AtFlags::SYMLINK_NOFOLLOW)?;
        require(
            rustix::fs::FileType::from_raw_mode(initial.st_mode)
                == rustix::fs::FileType::RegularFile
                && initial.st_nlink == 1,
            "expected an unshared regular file",
        )?;
        let f = File::from(openat(&self.0, name, READ, Mode::empty())?);
        let stamp = Stamp::new(f.metadata()?)?;
        require(
            (stamp.0[0], stamp.0[1]) == (initial.st_dev, initial.st_ino),
            "file replaced while opening",
        )?;
        Ok((f, stamp))
    }

    pub(super) fn verify(&self, name: &str, expected: Stamp) -> Result<()> {
        self.check_path()?;
        require(
            self.open(name)?.1 == expected,
            "file changed during operation",
        )
    }

    pub(super) fn read(&self, name: &str, limit: u64) -> Result<(Vec<u8>, Stamp)> {
        let (f, stamp) = self.open(name)?;
        let meta = f.metadata()?;
        if name == SECRET {
            require(
                meta.mode() & 0o777 == 0o600 && meta.uid() == self.0.metadata()?.uid(),
                "insecure request key",
            )?;
        }
        require(meta.len() <= limit, "oversized file")?;
        let mut bytes = Vec::new();
        f.take(limit + 1).read_to_end(&mut bytes)?;
        require(bytes.len() as u64 == meta.len(), "file changed during read")?;
        self.verify(name, stamp)?;
        Ok((bytes, stamp))
    }

    pub(super) fn secret(&self) -> Result<(String, Stamp)> {
        let (data, stamp) = self.read(SECRET, 64)?;
        let key = String::from_utf8(data).map_err(Error::other)?;
        require(hex(&key), "invalid request key")?;
        Ok((key, stamp))
    }

    pub(super) fn create(
        &self,
        name: &str,
        perms: u32,
        write: impl FnOnce(&mut File) -> Result<()>,
    ) -> Result<Stamp> {
        self.check_path()?;
        let mut f = File::from(openat(
            &self.0,
            name,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::from_raw_mode(0o600),
        )?);
        write(&mut f)?;
        f.set_permissions(std::fs::Permissions::from_mode(perms & 0o777))?;
        f.sync_all()?;
        let stamp = Stamp::new(f.metadata()?)?;
        self.verify(name, stamp)?;
        self.0.sync_all()?;
        Ok(stamp)
    }

    pub(super) fn save(&self, name: &str, bytes: &[u8]) -> Result<Stamp> {
        self.create(name, 0o600, |out| out.write_all(bytes))
    }

    pub(super) fn remove(&self, name: &str, stamp: Stamp) -> Result<()> {
        self.verify(name, stamp)?;
        unlinkat(&self.0, name, AtFlags::empty())?;
        self.0.sync_all()
    }

    pub(super) fn claim(&self, src: &str, dst: &str, expected: Stamp) -> Result<()> {
        self.verify(src, expected)?;
        renameat_with(&self.0, src, &self.0, dst, RenameFlags::NOREPLACE)?;
        self.verify(dst, expected)?;
        self.0.sync_all()
    }

    pub(super) fn swap(&self, a: &str, old: Stamp, b: &str, new: Stamp) -> Result<()> {
        self.verify(a, old)?;
        self.verify(b, new)?;
        let exchange = || renameat_with(&self.0, a, &self.0, b, RenameFlags::EXCHANGE);
        exchange()?;
        if let Err(error) = self
            .verify(a, new)
            .and_then(|_| self.verify(b, old))
            .and_then(|_| self.0.sync_all())
        {
            // A concurrent replacement must not silently authorize a
            // different region. Retain the backup and all recovery files.
            if self.verify(a, new).is_ok() || self.verify(b, old).is_ok() {
                exchange()?;
                self.0.sync_all()?;
            }
            return Err(error);
        }
        Ok(())
    }

    pub(super) fn publish(&self, bytes: &[u8], prior: Option<Stamp>) -> Result<()> {
        let staged = self.save(STAGE, bytes)?;
        if let Some(old) = prior {
            self.swap(REQUEST, old, STAGE, staged)?;
            self.remove(STAGE, old)
        } else {
            self.claim(STAGE, REQUEST, staged)
        }
    }
}
