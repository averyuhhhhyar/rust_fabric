// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! FolderSnapshot, McRegionReader and LegacyChunkStore. Callers pass
//! chunk coordinates, including for the pre-region base-36 file layout.
use super::{
    folder::{Folder, Input},
    invalid,
};
use crate::extent::schematic::nbt;
use flate2::read::{GzDecoder, ZlibDecoder};
use std::io::{self, Read};

const SECTOR: u64 = 4096;
const CHUNK_LIMIT: u64 = 64 << 20;

pub(super) enum ChunkStore {
    Region(String),
    Legacy,
}

impl ChunkStore {
    pub(super) fn find(root: &Folder) -> io::Result<Self> {
        if root.is_dir("region") {
            return Ok(Self::Region("region/".into()));
        }
        if root.is_file("region") {
            return Err(invalid("region is not a directory"));
        }
        let names = root.entries()?;
        for name in &names {
            if name.starts_with("DIM") && root.is_dir(&format!("{name}/region")) {
                return Ok(Self::Region(format!("{name}/region/")));
            }
        }
        if names.iter().any(|name| {
            name.starts_with('r')
                && (name.ends_with(".mca") || name.ends_with(".mcr"))
                && root.is_file(name)
        }) {
            return Ok(Self::Region(String::new()));
        }
        Ok(Self::Legacy)
    }

    pub(super) fn chunk_nbt(
        &self,
        root: &mut Folder,
        x: i32,
        z: i32,
    ) -> io::Result<Option<Vec<u8>>> {
        match self {
            Self::Legacy => {
                let Some(file) = root.open(&legacy_path(x, z))? else {
                    return Ok(None);
                };
                read_nbt(GzDecoder::new(file)).map(Some)
            }
            Self::Region(prefix) => {
                let path = format!("{prefix}r.{}.{}", x >> 5, z >> 5);
                for extension in ["mca", "mcr"] {
                    if let Some(mut file) = root.open(&format!("{path}.{extension}"))? {
                        return region_chunk(&mut file, x, z);
                    }
                }
                Ok(None)
            }
        }
    }
}

fn read_nbt(input: impl Read) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    input.take(CHUNK_LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > CHUNK_LIMIT {
        return Err(invalid("chunk exceeds the decoded size limit"));
    }
    nbt::validate(&bytes).map_err(|_| invalid("malformed chunk NBT"))?;
    Ok(bytes)
}

fn read_u32(input: &mut Input<'_>) -> io::Result<u32> {
    let mut raw = [0; 4];
    input.read_exact(&mut raw)?;
    Ok(u32::from_be_bytes(raw))
}

fn region_chunk(file: &mut Input<'_>, x: i32, z: i32) -> io::Result<Option<Vec<u8>>> {
    let entry = 4 * ((x & 31) + 32 * (z & 31)) as u64;
    file.skip(entry)?;
    let location = read_u32(file)?;
    if location == 0 {
        return Ok(None);
    }
    let sector = u64::from(location >> 8);
    let count = u64::from(location & 255);
    // Two header sectors, then at most 1024 independently addressable
    // 255-sector chunks. Bound the work even on compressed region files.
    if sector < 2 || count == 0 || sector + count > 2 + 1024 * 255 {
        return Err(invalid("invalid region sector span"));
    }
    file.skip(sector * SECTOR - entry - 4)?;
    let length = u64::from(read_u32(file)?);
    if length <= 1 || length + 4 > count * SECTOR {
        return Err(invalid("invalid chunk payload length"));
    }
    let mut kind = [0; 1];
    file.read_exact(&mut kind)?;
    let mut bytes = vec![0; length as usize - 1];
    file.read_exact(&mut bytes)?;
    match kind[0] {
        1 => read_nbt(GzDecoder::new(bytes.as_slice())).map(Some),
        2 => read_nbt(ZlibDecoder::new(bytes.as_slice())).map(Some),
        _ => Err(invalid("unsupported chunk compression")),
    }
}

fn base36(value: i32) -> String {
    let mut magnitude = value.unsigned_abs();
    let mut data = Vec::with_capacity(8);
    loop {
        data.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(magnitude % 36) as usize]);
        magnitude /= 36;
        if magnitude == 0 {
            break;
        }
    }
    if value < 0 {
        data.push(b'-');
    }
    data.into_iter().rev().map(char::from).collect()
}

fn legacy_path(x: i32, z: i32) -> String {
    format!(
        "{}/{}/c.{}.{}.dat",
        base36(x.rem_euclid(64)),
        base36(z.rem_euclid(64)),
        base36(x),
        base36(z)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negative_legacy_names_use_the_divisor_mod_for_each_directory() {
        assert_eq!(legacy_path(0, 10), "0/a/c.0.a.dat");
        assert_eq!(legacy_path(-1, -65), "1r/1r/c.-1.-1t.dat");
        assert_eq!(legacy_path(-64, 36), "0/10/c.-1s.10.dat");
        assert_eq!(base36(i32::MIN), "-zik0zk");
    }
}
