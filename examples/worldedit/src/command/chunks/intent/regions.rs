// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Anvil location table only. Preserve every timestamp, payload sector,
//! external chunk, entity and POI file.
use super::{
    BTreeMap, Error, PathBuf, Point, Profile, REQUEST, Request, Result, SECRET, Sign, Targets,
    files::{Dir, Stamp},
    require,
};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    os::unix::fs::MetadataExt,
};

const HEADER: usize = 8192;
const MAX_BYTES: u64 = 256 << 20;
const MAX_REGIONS: usize = 64;
type Groups = BTreeMap<(PathBuf, Point), Vec<(usize, Option<i32>)>>;

pub(super) fn groups(request: &Request) -> Result<Groups> {
    request.total()?;
    let mut regions = Groups::new();
    for batch in &request.batches {
        let cutoff = batch.cutoff()?;
        let mut add = |[x, z]: Point| -> Result<()> {
            let key = (batch.world_path.clone(), [x >> 5, z >> 5]);
            let slot = ((x & 31) + (z & 31) * 32) as usize;
            regions.entry(key).or_default().push((slot, cutoff));
            require(regions.len() <= MAX_REGIONS, "more than 64 region files")
        };
        if let Some(list) = &batch.chunks {
            for pos in list {
                add(*pos)?;
            }
        } else if let (Some([x, z]), Some([x1, z1])) = (batch.min_chunk, batch.max_chunk) {
            for j in z..=z1 {
                for i in x..=x1 {
                    add([i, j])?;
                }
            }
        }
    }
    Ok(regions)
}

fn clear(header: &mut [u8; HEADER], size: u64, cells: &[(usize, Option<i32>)]) -> Result<usize> {
    require(
        size >= HEADER as u64 && size.is_multiple_of(4096),
        "invalid region file length",
    )?;
    let mut ranges = Vec::new();
    for entry in header[..4096].as_chunks::<4>().0 {
        let loc = u32::from_be_bytes(*entry);
        if loc == 0 {
            continue;
        }
        let start = loc >> 8;
        let end = start + (loc & 255);
        require(
            start >= 2 && end > start && u64::from(end) * 4096 <= size,
            "invalid chunk location",
        )?;
        ranges.push((start, end));
    }
    ranges.sort_unstable();
    require(
        ranges.windows(2).all(|pair| pair[0].1 <= pair[1].0),
        "overlapping chunk sectors",
    )?;
    let mut count = 0;
    for &(slot, cutoff) in cells {
        let pos = 4 * slot;
        let modified = i32::from_be_bytes(header[4096 + pos..4100 + pos].try_into().unwrap());
        if cutoff.is_none_or(|before| modified < before) {
            header[pos..pos + 4].fill(0);
            count += 1;
        }
    }
    Ok(count)
}

struct Image {
    dir: Dir,
    name: String,
    file: File,
    old: Stamp,
    header: Box<[u8; HEADER]>,
    size: u64,
    backup: String,
    pending: String,
}

impl Image {
    fn copy(&mut self, backup: bool) -> Result<Stamp> {
        self.dir.verify(&self.name, self.old)?;
        let mode = self.file.metadata()?.mode();
        let partial = format!(".{}.worldedit-backup-new", self.name);
        let target = if backup { &partial } else { &self.pending };
        let stamp = self.dir.create(target, mode, |out| {
            let offset = if backup {
                0
            } else {
                out.write_all(self.header.as_slice())?;
                HEADER as u64
            };
            self.file.seek(SeekFrom::Start(offset))?;
            let copied = std::io::copy(&mut (&mut self.file).take(self.size - offset), out)?;
            require(copied == self.size - offset, "incomplete region copy")
        })?;
        self.dir.verify(&self.name, self.old)?;
        if backup {
            self.dir.claim(target, &self.backup, stamp)?;
        }
        Ok(stamp)
    }

    fn exchange(&self, new: Stamp) -> Result<()> {
        self.dir.swap(&self.name, self.old, &self.pending, new)
    }
}

impl Profile {
    fn prepare(request: &Request, pinned: &Targets) -> Result<(Vec<Image>, usize)> {
        let mut total = 0u64;
        let mut edits = Vec::new();
        let mut hits = 0;
        for ((dimension, [x, z]), cells) in groups(request)? {
            let owner = pinned
                .get(&dimension)
                .ok_or_else(|| Error::other("missing authenticated dimension"))?;
            let Some(region) = &owner.region else {
                continue;
            };
            let dir = region.copy_handle()?;
            let name = format!("r.{x}.{z}.mca");
            if !dir.exists(&name)? {
                continue;
            }
            let (mut file, old) = dir.open(&name)?;
            file.try_lock().map_err(Error::other)?;
            let size = file.metadata()?.len();
            total = total.saturating_add(size);
            require(total <= MAX_BYTES, "more than 256 MiB of region data")?;
            let mut header = Box::new([0; HEADER]);
            file.read_exact(header.as_mut_slice())?;
            let matched = clear(&mut header, size, &cells)?;
            if matched == 0 {
                continue;
            }
            hits += matched;
            let mut backup = format!("{name}.bak");
            if dir.exists(&backup)? {
                backup = format!("{name}.{}.bak", &request.signature[..16]);
            }
            let pending = format!(".{name}.worldedit-new");
            require(
                !dir.exists(&backup)? && !dir.exists(&pending)?,
                "region recovery files already exist",
            )?;
            edits.push(Image {
                dir,
                name,
                file,
                old,
                header,
                size,
                backup,
                pending,
            });
        }
        Ok((edits, hits))
    }

    pub(super) fn consume(&self, sign: &mut Sign<'_>) -> Result<usize> {
        self.consume_with(sign, |_| Ok(()))
    }

    pub(super) fn consume_with(
        &self,
        sign: &mut Sign<'_>,
        mut before: impl FnMut(usize) -> Result<()>,
    ) -> Result<usize> {
        let _config = self.config.lock()?;
        let _world = self.world.lock()?;
        let (key, secret) = self.world.secret()?;
        let mut pinned = Targets::new();
        let (request, receipt) = self.pending(&key, sign, &mut pinned)?;
        // Consume the authentication ticket first. Even a process crash
        // must not apply this authorization to subsequently generated chunks.
        const TAKEN: &str = ".worldedit-delete.claimed";
        const ACTIVE: &str = ".delete_chunks.processing";
        self.world.claim(SECRET, TAKEN, secret)?;
        self.config.claim(REQUEST, ACTIVE, receipt)?;
        let (mut edits, hits) = Self::prepare(&request, &pinned)?;
        let mut staged = Vec::with_capacity(edits.len());
        for image in &mut edits {
            image.copy(true)?;
            staged.push(image.copy(false)?);
        }
        for (i, (image, &new)) in edits.iter().zip(&staged).enumerate() {
            if let Err(error) = before(i).and_then(|_| image.exchange(new)) {
                let mut failed = false;
                for (prior, &staged) in edits[..i].iter().zip(&staged).rev() {
                    if prior
                        .dir
                        .swap(&prior.name, staged, &prior.pending, prior.old)
                        .is_err()
                    {
                        failed = true;
                    }
                }
                require(!failed, "rollback incomplete; restore the region backups")?;
                return Err(error);
            }
        }
        for image in edits {
            image.dir.remove(&image.pending, image.old)?;
        }
        self.config.remove(ACTIVE, receipt)?;
        self.world.remove(TAKEN, secret)?;
        Ok(hits)
    }
}
