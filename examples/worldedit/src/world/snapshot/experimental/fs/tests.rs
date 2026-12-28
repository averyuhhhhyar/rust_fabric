// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use flate2::{
    Compression,
    write::{GzEncoder, ZlibEncoder},
};
use std::{
    fs,
    io::{Cursor, Write},
};
use zip::{ZipWriter, write::SimpleFileOptions};

const ROOT: &[u8] = b"\x0a\x00\x00\x03\x00\x01X\x00\x00\x00\x2a\x00";
const STAMP: &str = "2018-01-01T12_00_00";

fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut out = GzEncoder::new(Vec::new(), Compression::default());
    out.write_all(bytes).unwrap();
    out.finish().unwrap()
}

fn region(kind: u8, chunk: &[u8]) -> Vec<u8> {
    let payload = if kind == 1 {
        gzip(chunk)
    } else {
        let mut compressed = ZlibEncoder::new(Vec::new(), Compression::default());
        compressed.write_all(chunk).unwrap();
        compressed.finish().unwrap()
    };
    let mut bytes = vec![0; 3 * 4096];
    // Chunk (31, 1). A second filename references the same local chunk.
    let cell = (31 + 32) * 4;
    bytes[cell..cell + 4].copy_from_slice(&[0, 0, 2, 1]);
    bytes[8192..8196].copy_from_slice(&(1 + payload.len() as u32).to_be_bytes());
    bytes[8196] = kind;
    bytes[8197..8197 + payload.len()].copy_from_slice(&payload);
    bytes
}

fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    for &(name, bytes) in files {
        if name.ends_with('/') {
            zip.add_directory(name, options).unwrap();
        } else {
            zip.start_file(name, options).unwrap();
            zip.write_all(bytes).unwrap();
        }
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn root_is_absolute_and_identifiers_are_confined() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("backups");
    fs::create_dir_all(root.join("World Alpha")).unwrap();
    fs::create_dir(dir.path().join("outside")).unwrap();
    let db = FileSystemSnapshotDatabase::new(root.join(".")).unwrap();
    assert_eq!(db.root(), root.canonicalize().unwrap());
    assert!(db.get_snapshot_infos("World Alpha").unwrap().is_empty());
    assert_eq!(
        db.get_snapshot("old/../World Alpha")
            .unwrap()
            .unwrap()
            .info()
            .id,
        "World Alpha"
    );
    for id in [
        "",
        "..",
        "../../outside",
        "old/../../outside",
        "/outside",
        "a\0b",
    ] {
        assert!(db.get_snapshot(id).unwrap().is_none());
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(dir.path().join("outside"), root.join("escape")).unwrap();
        assert!(db.get_snapshot("escape").unwrap().is_none());
    }
}

#[test]
fn discovers_standalone_timestamped_and_nested_worlds() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let beta = archive(&[
        ("World Beta/", &[]),
        ("__MACOSX/", &[]),
        ("World Beta/level.dat", &[]),
        ("World Beta/region/r.0.0.mca", &region(1, ROOT)),
        ("World Beta/region/r.1.1.mcr", &region(2, ROOT)),
    ]);
    fs::write(root.join("World Beta.zip"), &beta).unwrap();
    let outer = archive(&[
        ("World Alpha/level.dat", &[]),
        ("World Alpha/DIM-42/region/r.0.0.mca", &region(1, ROOT)),
        ("World Alpha/DIM-42/region/r.1.1.mcr", &region(2, ROOT)),
        ("World Beta.zip", &beta),
    ]);
    fs::write(root.join(format!("{STAMP}.zip")), &outer).unwrap();
    let path = root.join("World Alpha/2017_12_31/World Alpha");
    fs::create_dir_all(&path).unwrap();
    fs::write(path.join("level.dat"), []).unwrap();
    fs::write(path.join("r.0.0.mca"), region(1, ROOT)).unwrap();
    fs::write(path.join("r.1.1.mcr"), region(2, ROOT)).unwrap();
    let db = FileSystemSnapshotDatabase::new(root).unwrap();
    for world in ["World Alpha", "World Beta"] {
        let entries = db.get_snapshot_infos(world).unwrap();
        assert_eq!(entries.len(), 2);
        for info in entries {
            if info.id.starts_with(STAMP) {
                assert_eq!(info.date, SnapshotDate::Local([2018, 1, 1, 12, 0, 0]));
            } else if world == "World Alpha" {
                assert_eq!(info.date, SnapshotDate::Local([2017, 12, 31, 0, 0, 0]));
            }
            let mut snapshot = db.get_snapshot(&info.id).unwrap().unwrap();
            assert_eq!(snapshot.info(), &info);
            assert_eq!(snapshot.chunk_nbt(31, 1).unwrap().as_deref(), Some(ROOT));
            assert_eq!(snapshot.chunk_nbt(63, 33).unwrap().as_deref(), Some(ROOT));
            assert_eq!(snapshot.chunk_nbt(31, 0).unwrap(), None);
            assert_eq!(snapshot.chunk_nbt(-1, -1).unwrap(), None);
        }
    }
}

#[test]
fn a_snapshot_owns_its_files_and_finds_old_base36_chunks() {
    let dir = tempfile::tempdir().unwrap();
    let world = dir.path().join("Alpha");
    fs::create_dir_all(world.join("1r/1r")).unwrap();
    fs::write(world.join("level.dat"), []).unwrap();
    fs::write(world.join("1r/1r/c.-1.-1t.dat"), gzip(ROOT)).unwrap();
    let db = FileSystemSnapshotDatabase::new(dir.path()).unwrap();
    let entries = db.get_snapshot_infos("Alpha").unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(
        entries[0].date,
        SnapshotDate::Modified(fs::metadata(&world).unwrap().modified().unwrap())
    );
    let mut snapshot = db.get_snapshot("Alpha").unwrap().unwrap();
    drop(db);
    assert_eq!(snapshot.chunk_nbt(-1, -65).unwrap().as_deref(), Some(ROOT));
}

#[test]
fn corrupt_region_entries_fail_before_returning_any_nbt() {
    let dir = tempfile::tempdir().unwrap();
    let region_path = dir.path().join("Alpha/region");
    fs::create_dir_all(&region_path).unwrap();
    let db = FileSystemSnapshotDatabase::new(dir.path()).unwrap();
    let mut snapshot = db.get_snapshot("Alpha").unwrap().unwrap();
    let mut header = region(1, ROOT);
    header[252 + 2] = 1;
    let mut oversized = region(1, ROOT);
    oversized[8192..8196].copy_from_slice(&4096u32.to_be_bytes());
    let mut short = region(2, ROOT);
    short.truncate(8200);
    for data in [
        header,
        oversized,
        short,
        region(8, ROOT),
        region(1, &[10, 0, 0, 3, 0]),
        region(2, &[0]),
    ] {
        fs::write(region_path.join("r.0.0.mca"), data).unwrap();
        assert!(snapshot.chunk_nbt(31, 1).is_err());
    }
}

#[test]
fn legacy_snapshot_reopens_exact_names_and_world_only() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let nested = root.join("world/backup");
    fs::create_dir_all(nested.join("region")).unwrap();
    let db = FileSystemSnapshotDatabase::new(root).unwrap();
    assert!(
        db.legacy_snapshot("world/backup", "world")
            .unwrap()
            .is_none()
    );
    fs::write(nested.join("level.dat"), []).unwrap();
    let data = region(2, ROOT);
    fs::write(nested.join("region/r.0.0.mca"), &data).unwrap();
    let archive = archive(&[
        ("wrong/region/r.0.0.mca", b"bad"),
        ("world/level.dat", b""),
        ("world/region/r.0.0.mcr", &data),
        ("world/DIM-1/region/r.1.0.mca", &data),
    ]);
    fs::write(root.join("world.ZIP"), &archive).unwrap();
    for id in ["world.ZIP", "world/backup"] {
        let mut backup = db.legacy_snapshot(id, "world").unwrap().unwrap();
        assert_eq!(backup.info().id, id);
        assert_eq!(backup.chunk_nbt(31, 1).unwrap().unwrap(), ROOT);
        assert!(backup.chunk_nbt(63, 1).unwrap().is_none());
    }
    for id in [
        "world/../world.ZIP",
        "world.ZIP/world",
        "world//backup",
        "world/./backup",
        "/world.ZIP",
        "../world",
        "world/backup/region",
        "snapfs://world.ZIP",
    ] {
        assert!(db.legacy_snapshot(id, "world").unwrap().is_none(), "{id}");
    }
    for world in ["..", "other", "world/../world", "/world"] {
        assert!(db.legacy_snapshot("world.ZIP", world).unwrap().is_none());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        symlink("world.ZIP", root.join("linked.zip")).unwrap();
        symlink("world", root.join("link")).unwrap();
        for id in ["linked.zip", "link/backup"] {
            assert!(db.legacy_snapshot(id, "world").unwrap().is_none());
        }
        symlink("r.0.0.mca", nested.join("region/r.1.0.mca")).unwrap();
        assert!(
            db.legacy_snapshot("world/backup", "world")
                .unwrap()
                .unwrap()
                .chunk_nbt(63, 1)
                .unwrap()
                .is_none()
        );
    }
    assert_eq!(fs::read(root.join("world.ZIP")).unwrap(), archive);
}

#[test]
fn legacy_directory_does_not_probe_other_dimensions() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("backup");
    fs::create_dir_all(root.join("DIM-1/region")).unwrap();
    fs::create_dir_all(root.join("0/a")).unwrap();
    fs::write(root.join("level.dat"), []).unwrap();
    fs::write(root.join("DIM-1/region/r.0.0.mca"), region(2, ROOT)).unwrap();
    fs::write(root.join("0/a/c.0.a.dat"), gzip(ROOT)).unwrap();
    let db = FileSystemSnapshotDatabase::new(dir.path()).unwrap();
    let mut backup = db.legacy_snapshot("backup", "world").unwrap().unwrap();
    assert!(backup.chunk_nbt(31, 1).unwrap().is_none());
    assert_eq!(backup.chunk_nbt(0, 10).unwrap().unwrap(), ROOT);
}
