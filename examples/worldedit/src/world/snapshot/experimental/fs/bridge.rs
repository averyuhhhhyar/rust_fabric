// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Call-scoped filesystem access for the public JVM snapshot API.
//! Return bytes required (zero for no match), or -1 for an error. A short
//! destination receives nothing. A retry observes a fresh filesystem view.

use super::{FileSystemSnapshotDatabase, SnapshotDate, SnapshotInfo, date, invalid};
use std::{
    io::{self, Write},
    path::Path,
    time::UNIX_EPOCH,
};

const INDEX_LIMIT: usize = 16 << 20;
pub(crate) const MAX_PATH: usize = 1 << 16;

fn text(bytes: &[u8]) -> io::Result<&str> {
    if bytes.is_empty() || bytes.len() > MAX_PATH || bytes.contains(&0) {
        return Err(invalid("invalid snapshot name"));
    }
    std::str::from_utf8(bytes).map_err(|_| invalid("snapshot name is not UTF-8"))
}

fn database(root: &[u8]) -> io::Result<FileSystemSnapshotDatabase> {
    let path = Path::new(text(root)?);
    if !path.is_absolute() {
        return Err(invalid("snapshot root must be absolute"));
    }
    let db = FileSystemSnapshotDatabase::new(path)?;
    if db.root() != path {
        return Err(invalid("snapshot root has moved"));
    }
    Ok(db)
}

// Each record is big-endian: u32 identifier length, UTF-8 bytes, then
// a one-byte tag and twelve date bytes. Local dates preserve civil time
// until the JVM applies its ZoneId. File timestamps keep nanoseconds.
pub(crate) fn write_info(info: &SnapshotInfo, out: &mut &mut [u8]) -> io::Result<()> {
    out.write_all(&(info.id.len() as u32).to_be_bytes())?;
    out.write_all(info.id.as_bytes())?;
    match info.date {
        SnapshotDate::Local(parts) => {
            out.write_all(&[0])?;
            for part in parts {
                out.write_all(&part.to_be_bytes())?;
            }
        }
        SnapshotDate::Modified(time) => {
            let nanos = match time.duration_since(UNIX_EPOCH) {
                Ok(span) => span.as_nanos() as i128,
                Err(error) => -(error.duration().as_nanos() as i128),
            };
            let seconds = i64::try_from(nanos.div_euclid(1_000_000_000))
                .map_err(|_| invalid("snapshot time out of range"))?;
            out.write_all(&[1])?;
            out.write_all(&seconds.to_be_bytes())?;
            out.write_all(&(nanos.rem_euclid(1_000_000_000) as u32).to_be_bytes())?;
        }
    }
    Ok(())
}

fn metadata(root: &[u8], query: &[u8], list: bool, mut out: &mut [u8]) -> io::Result<i32> {
    let db = database(root)?;
    let query = text(query)?;
    let mut infos = Vec::new();
    let mut size = 0;
    let mut collect = |info: SnapshotInfo| {
        if info.id.len() > MAX_PATH
            || size + 17 + info.id.len() > INDEX_LIMIT
            || infos.len() >= 65_536
        {
            return Err(invalid("snapshot index too large"));
        }
        size += 17 + info.id.len();
        infos.push(info);
        Ok(())
    };
    if list {
        db.visit_snapshot_infos(query, &mut collect)?;
    } else if let Some(snapshot) = db.get_snapshot(query)? {
        collect(snapshot.info)?;
    }
    if out.len() >= size {
        for info in &infos {
            write_info(info, &mut out)?;
        }
    }
    Ok(size as i32)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.SnapshotStorage", abi = "panama")]
fn index(root: &[u8], query: &[u8], list: bool, out: &mut [u8]) -> i32 {
    metadata(root, query, list, out).unwrap_or(-1)
}

fn read(root: &[u8], id: &[u8], x: i32, z: i32, out: &mut [u8]) -> io::Result<i32> {
    let Some(mut snapshot) = database(root)?.get_snapshot(text(id)?)? else {
        return Ok(0);
    };
    let Some(data) = snapshot.chunk_nbt(x, z)? else {
        return Ok(0);
    };
    // The chunk reader already enforces its 64 MiB decoded limit and NBT validation.
    if let Some(bytes) = out.get_mut(..data.len()) {
        bytes.copy_from_slice(&data);
    }
    Ok(data.len() as i32)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.SnapshotStorage", abi = "panama")]
fn chunk(root: &[u8], id: &[u8], x: i32, z: i32, out: &mut [u8]) -> i32 {
    read(root, id, x, z, out).unwrap_or(-1)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.SnapshotStorage", abi = "panama")]
fn civil(path: &[u8], output: &mut [i32]) -> bool {
    let Ok(path) = text(path) else { return false };
    let Some(parts) = Path::new(path)
        .iter()
        .rev()
        .filter_map(|part| part.to_str())
        .find_map(date::fields)
    else {
        return false;
    };
    if output.len() != parts.len() {
        return false;
    }
    output.copy_from_slice(&parts.map(i32::from));
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, time::Duration};

    #[test]
    fn java_parser_selects_the_last_matching_name_before_calendar_validation() {
        let mut time = [0; 6];
        let path = b"2000-1-1/2023-02-29T12_30_60/region";
        assert!(civil(path, &mut time));
        assert_eq!(time, [2023, 2, 29, 12, 30, 60]);
        assert!(!civil(b"2023-02/missing", &mut time));
        assert!(!civil(path, &mut time[..5]));
        assert_eq!(time, [2023, 2, 29, 12, 30, 60]);
    }

    #[test]
    fn negative_epoch_and_local_time_have_fixed_width() {
        let mut raw = [0_u8; 18];
        let mut info = SnapshotInfo {
            id: "a".into(),
            date: SnapshotDate::Modified(UNIX_EPOCH - Duration::from_nanos(1)),
        };
        write_info(&info, &mut raw.as_mut_slice()).unwrap();
        assert_eq!(raw[5], 1);
        assert_eq!(&raw[6..14], &(-1_i64).to_be_bytes());
        assert_eq!(&raw[14..], &999_999_999_u32.to_be_bytes());
        info.date = SnapshotDate::Local([2026, 2, 8, 13, 45, 3]);
        write_info(&info, &mut raw.as_mut_slice()).unwrap();
        assert_eq!(&raw[5..], &[0, 7, 234, 0, 2, 0, 8, 0, 13, 0, 45, 0, 3]);
    }

    #[test]
    fn short_and_invalid_inputs_do_not_overwrite_the_destination() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().canonicalize().unwrap();
        fs::create_dir(path.join("World")).unwrap();
        fs::write(path.join("World/level.dat"), []).unwrap();
        let root = path.to_str().unwrap().as_bytes();
        let mut bytes = [0xff; 22];
        assert_eq!(index(root, b"World", true, &mut bytes[..21]), 22);
        assert_eq!(index(root, b"../World", false, &mut bytes), 0);
        assert_eq!(index(b".", b"World", false, &mut bytes), -1);
        assert_eq!(chunk(root, b"\xff", 1, 2, &mut bytes), -1);
        assert_eq!(bytes, [0xff; 22]);
        assert_eq!(index(root, b"World", false, &mut bytes), 22);
        assert_eq!(&bytes[..9], b"\0\0\0\x05World");
    }

    #[cfg(unix)]
    #[test]
    fn snapshots_do_not_follow_links_outside_the_root() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let base = root.join("base");
        let outside = root.join("outside");
        fs::create_dir(&base).unwrap();
        fs::create_dir(&outside).unwrap();
        symlink(&outside, base.join("escape")).unwrap();
        let mut bytes = [0xff; 32];
        assert!(
            index(
                base.to_str().unwrap().as_bytes(),
                b"escape",
                false,
                &mut bytes
            ) <= 0
        );
        assert_eq!(bytes, [0xff; 32]);
    }
}
