// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Read-only directory and ZIP traversal. Files under an archive always stay
//! inside it. No entry name is interpreted as an operating system path.
use super::{SnapshotDate, invalid};
use cap_std::fs::Dir;
use std::{
    collections::BTreeSet,
    fs::File,
    io::{self, BufReader, Cursor, Read, Seek},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use zip::{ExtraField, ZipArchive, read::ZipFile};

trait ReadSeek: Read + Seek {}
impl<R: Read + Seek> ReadSeek for R {}
type Reader = Box<dyn ReadSeek + Send>;

/// A timestamp ZIP may contain a world ZIP. The outer file stays seekable
/// on disk. Bound the inner file before making it seekable in memory.
const INNER_LIMIT: u64 = 256 << 20;

struct Archive {
    files: ZipArchive<Reader>,
    prefix: String,
    outer_time: SystemTime,
    nested: bool,
}

impl Archive {
    fn open(input: Reader, name: &str, outer_time: SystemTime, nested: bool) -> io::Result<Self> {
        let files = ZipArchive::new(input)?;
        if files.len() > 1 << 20 {
            return Err(invalid("too many ZIP entries"));
        }
        let mut root = Self {
            files,
            prefix: String::new(),
            outer_time,
            nested,
        };
        // ArchiveNioSupports.skipRootSameName tolerates sibling metadata
        // directories such as __MACOSX, but no regular files at the root.
        if let Some(base) = name.strip_suffix(".zip")
            && !base.is_empty()
            && root.is_dir(base)
            && root.files.file_names_raw().all(|key| key.contains(&b'/'))
        {
            root.prefix = format!("{base}/");
        }
        Ok(root)
    }

    fn is_dir(&self, path: &str) -> bool {
        let prefix = format!("{}{path}/", self.prefix);
        self.files
            .file_names_raw()
            .any(|name| name.starts_with(prefix.as_bytes()))
    }

    fn modified(&mut self) -> io::Result<SnapshotDate> {
        if let Some(index) = self.files.index_for_name(&self.prefix) {
            let entry = self.files.by_index(index)?;
            if let Some(time) = entry.extra_data_fields().find_map(|field| match field {
                ExtraField::ExtendedTimestamp(stamp) => stamp.mod_time(),
                _ => None,
            }) {
                return Ok(SnapshotDate::Modified(
                    UNIX_EPOCH + Duration::from_secs(u64::from(time)),
                ));
            }
            if let Some(date) = entry.last_modified() {
                return Ok(SnapshotDate::Local([
                    date.year(),
                    u16::from(date.month()),
                    u16::from(date.day()),
                    u16::from(date.hour()),
                    u16::from(date.minute()),
                    u16::from(date.second()),
                ]));
            }
        }
        Ok(SnapshotDate::Modified(self.outer_time))
    }

    fn entries(&self) -> io::Result<Vec<String>> {
        let mut names = BTreeSet::new();
        for name in self.files.file_names() {
            let name = name?;
            if let Some(relative) = name.strip_prefix(&self.prefix) {
                let first = relative.split('/').next().unwrap_or_default();
                if valid_component(first) {
                    names.insert(first.to_owned());
                }
            }
        }
        Ok(names.into_iter().collect())
    }

    fn descend(mut self, name: &str) -> io::Result<Option<Self>> {
        if self.is_dir(name) {
            self.prefix.push_str(name);
            self.prefix.push('/');
            return Ok(Some(self));
        }
        if !name.ends_with(".zip") || self.nested {
            return Ok(None);
        }
        let Some(index) = self.files.index_for_name(&format!("{}{name}", self.prefix)) else {
            return Ok(None);
        };
        let file = self.files.by_index(index)?;
        if file.size() > INNER_LIMIT || !file.is_file() {
            return Err(invalid("invalid nested archive"));
        }
        let mut bytes = Vec::new();
        file.take(INNER_LIMIT + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > INNER_LIMIT {
            return Err(invalid("nested archive too large"));
        }
        Self::open(Box::new(Cursor::new(bytes)), name, self.outer_time, true).map(Some)
    }
}

pub(super) fn valid_component(name: &str) -> bool {
    !matches!(name, "" | "." | "..")
        && !name.contains(['/', '\\', '\0'])
        && matches!(
            std::path::Path::new(name).components().next(),
            Some(std::path::Component::Normal(_))
        )
}

enum Storage {
    Directory(Dir),
    Legacy(Dir),
    Packed(Box<Archive>),
}

pub(super) struct Folder(Storage);

impl Folder {
    pub fn new(dir: Dir) -> Self {
        Self(Storage::Directory(dir))
    }

    pub fn legacy_directory(dir: Dir) -> Self {
        Self(Storage::Legacy(dir))
    }

    pub fn legacy_archive(
        file: File,
        world: &str,
        modified: SystemTime,
    ) -> io::Result<Option<Self>> {
        let mut zip = Archive::open(Box::new(BufReader::new(file)), "", modified, true)?;
        if !zip.is_dir(world) {
            return Ok(None);
        }
        zip.prefix = format!("{world}/");
        Ok(Some(Self(Storage::Packed(Box::new(zip)))))
    }

    pub fn modified(&mut self) -> io::Result<SnapshotDate> {
        match &mut self.0 {
            Storage::Directory(dir) | Storage::Legacy(dir) => Ok(SnapshotDate::Modified(
                dir.dir_metadata()?.modified()?.into_std(),
            )),
            Storage::Packed(zip) => zip.modified(),
        }
    }

    pub fn entries(&self) -> io::Result<Vec<String>> {
        match &self.0 {
            Storage::Directory(dir) | Storage::Legacy(dir) => {
                let mut names = vec![];
                for entry in dir.entries()? {
                    let entry = entry?;
                    let kind = entry.file_type()?;
                    if (kind.is_file() || kind.is_dir())
                        && let Ok(name) = entry.file_name().into_string()
                        && valid_component(&name)
                    {
                        names.push(name);
                    }
                }
                Ok(names)
            }
            Storage::Packed(zip) => zip.entries(),
        }
    }

    pub fn is_dir(&self, path: &str) -> bool {
        match &self.0 {
            Storage::Directory(dir) => dir.is_dir(path),
            Storage::Legacy(dir) => dir.symlink_metadata(path).is_ok_and(|m| m.is_dir()),
            Storage::Packed(zip) => zip.is_dir(path),
        }
    }

    pub fn is_file(&self, path: &str) -> bool {
        match &self.0 {
            Storage::Directory(dir) => dir.is_file(path),
            Storage::Legacy(dir) => {
                // Only relative region or classic chunk paths produced by
                // ChunkStore. Keep links out even within a trusted backup.
                let path = std::path::Path::new(path);
                path.ancestors()
                    .skip(1)
                    .filter(|p| !p.as_os_str().is_empty())
                    .all(|parent| dir.symlink_metadata(parent).is_ok_and(|m| m.is_dir()))
                    && dir.symlink_metadata(path).is_ok_and(|m| m.is_file())
            }
            Storage::Packed(zip) => zip
                .files
                .index_for_name(&format!("{}{path}", zip.prefix))
                .is_some(),
        }
    }

    /// Narrow the directory capability for each path component. The previous
    /// directory or ZIP is dropped as soon as its child becomes the root.
    pub fn descend(self, name: &str) -> io::Result<Option<Self>> {
        if !valid_component(name) {
            return Ok(None);
        }
        let storage = match self.0 {
            Storage::Directory(dir) if dir.is_dir(name) => Storage::Directory(dir.open_dir(name)?),
            Storage::Directory(dir) if name.ends_with(".zip") && dir.is_file(name) => {
                let file = dir.open(name)?.into_std();
                let modified = file.metadata()?.modified()?;
                let input = Box::new(BufReader::new(file));
                Storage::Packed(Box::new(Archive::open(input, name, modified, false)?))
            }
            Storage::Directory(_) | Storage::Legacy(_) => return Ok(None),
            Storage::Packed(zip) => {
                let Some(zip) = zip.descend(name)? else {
                    return Ok(None);
                };
                Storage::Packed(Box::new(zip))
            }
        };
        Ok(Some(Self(storage)))
    }

    pub fn open(&mut self, path: &str) -> io::Result<Option<Input<'_>>> {
        if !self.is_file(path) {
            return Ok(None);
        }
        let stream = match &mut self.0 {
            Storage::Directory(dir) | Storage::Legacy(dir) => {
                Stream::File(dir.open(path)?.into_std())
            }
            Storage::Packed(zip) => {
                let entry = zip.files.by_name(&format!("{}{path}", zip.prefix))?;
                if !entry.is_file() {
                    return Err(invalid("expected an ordinary ZIP entry"));
                }
                Stream::Entry(Box::new(entry))
            }
        };
        Ok(Some(Input(stream)))
    }
}

enum Stream<'a> {
    File(File),
    Entry(Box<ZipFile<'a, Reader>>),
}

pub(super) struct Input<'a>(Stream<'a>);

impl Input<'_> {
    /// Raw region files are seekable. For compressed ZIP members consume
    /// only as far as the requested sector, never inflate the entire archive.
    pub fn skip(&mut self, bytes: u64) -> io::Result<()> {
        match &mut self.0 {
            Stream::File(f) => f.seek_relative(bytes as i64),
            Stream::Entry(e) => {
                if io::copy(&mut e.take(bytes), &mut io::sink())? != bytes {
                    return Err(invalid("truncated region"));
                }
                Ok(())
            }
        }
    }
}

impl Read for Input<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match &mut self.0 {
            Stream::File(f) => f.read(buf),
            Stream::Entry(e) => e.read(buf),
        }
    }
}
