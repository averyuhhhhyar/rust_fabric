// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use std::{fs, os::unix::fs::symlink};
use tempfile::TempDir;

// Verify exact request/body binding without a running JVM. Production uses
// JCA HmacSHA256; this fixture only remembers literal issued strings.
#[derive(Default)]
struct Issued(Vec<(String, String)>);

impl Issued {
    fn signer(&mut self) -> impl FnMut(&str, &str, &str) -> Result<String> + '_ {
        |key, body, expected| {
            if key.is_empty() {
                return Ok(format!("{:064x}", 1000 + self.0.len()));
            }
            let pair = (key.to_owned(), body.to_owned());
            if expected.is_empty() {
                self.0.push(pair);
                Ok(format!("{:064x}", self.0.len()))
            } else {
                let n = usize::from_str_radix(expected, 16).unwrap();
                Ok(if n > 0 && self.0.get(n - 1) == Some(&pair) {
                    expected.to_owned()
                } else {
                    String::new()
                })
            }
        }
    }
}

struct Fixture {
    temp: TempDir,
    world: PathBuf,
    config: PathBuf,
    dimension: PathBuf,
    marker: PathBuf,
    source: PathBuf,
    backup: PathBuf,
}

fn sample() -> Vec<u8> {
    let mut bytes = vec![0; 4 * 4096];
    bytes[..4].copy_from_slice(&513_i32.to_be_bytes());
    bytes[4..8].copy_from_slice(&769_i32.to_be_bytes());
    bytes[4096..4100].copy_from_slice(&100_i32.to_be_bytes());
    bytes[4100..4104].copy_from_slice(&200_i32.to_be_bytes());
    bytes[8192..].fill(65);
    bytes
}

impl Fixture {
    fn fresh() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let world = temp.path().join("world");
        let dimension = world.join("dimensions/minecraft/overworld");
        fs::create_dir_all(dimension.join("region")).unwrap();
        let config = temp.path().join("config");
        fs::create_dir_all(config.join("worldedit")).unwrap();
        let marker = config.join("worldedit").join(REQUEST);
        let source = dimension.join("region/r.0.0.mca");
        let backup = source.with_extension("mca.bak");
        fs::write(&source, sample()).unwrap();
        Self {
            temp,
            world,
            config,
            dimension,
            marker,
            source,
            backup,
        }
    }

    fn profile(&self) -> Profile {
        let scope = format!("{}\n{}\n", self.world.display(), self.dimension.display());
        Profile::open(files::Dir::config(&self.config).unwrap(), &scope).unwrap()
    }

    fn batch(&self) -> Batch {
        let mut b = Batch::new(self.dimension.clone(), Some(200));
        b.min_chunk = Some([0, 0]);
        b.max_chunk = Some([1, 0]);
        b
    }

    fn enqueue(&self) -> Issued {
        let mut issued = Issued::default();
        assert_eq!(
            self.profile()
                .enqueue(self.batch(), &mut issued.signer())
                .unwrap(),
            (2, 2)
        );
        issued
    }

    fn unchanged(&self) {
        assert_eq!(fs::read(&self.source).unwrap(), sample());
    }
}

#[test]
fn next_start_consumes_only_strictly_older_terrain_and_keeps_payload() {
    let q = Fixture::fresh();
    let mut issued = q.enqueue();
    let json = fs::read(&q.marker).unwrap();
    let format: serde_json::Value = serde_json::from_slice(&json).unwrap();
    assert_eq!(format["batches"][0]["minChunk"], serde_json::json!([0, 0]));
    assert_eq!(
        format["batches"][0]["deletionPredicates"][0]["value"],
        "200"
    );
    assert!(
        !format["batches"][0]
            .as_object()
            .unwrap()
            .contains_key("chunks")
    );
    q.unchanged();
    let count = q.profile().consume(&mut issued.signer()).unwrap();
    assert_eq!(count, 1);
    let mut expected = sample();
    expected[..4].fill(0);
    assert_eq!(fs::read(&q.source).unwrap(), expected);
    assert_eq!(fs::read(&q.backup).unwrap(), sample());
    assert!(!q.marker.exists() && !q.world.join(SECRET).exists());
    fs::write(&q.marker, json).unwrap();
    assert!(q.profile().consume(&mut issued.signer()).is_err());
    assert_eq!(fs::read(&q.source).unwrap(), expected);
}

#[test]
fn overlapping_batches_keep_original_backup_and_filter_negative_chunks() {
    let q = Fixture::fresh();
    let mut issued = q.enqueue();
    fs::write(&q.backup, b"prior").unwrap();
    let adjacent = q.source.with_file_name("r.-1.-1.mca");
    fs::write(&adjacent, sample()).unwrap();
    let mut b = Batch::new(q.dimension.clone(), None);
    b.chunks = Some(vec![[-32, -32], [0, 0], [1, 0]]);
    let p = q.profile();
    assert_eq!(p.enqueue(b, &mut issued.signer()).unwrap(), (3, 5));
    assert_eq!(p.consume(&mut issued.signer()).unwrap(), 4);
    assert_eq!(fs::read(&q.backup).unwrap(), b"prior");
    assert_eq!(fs::read(&q.source).unwrap()[..8], [0; 8]);
    assert_eq!(fs::read(&adjacent).unwrap()[..8], [0, 0, 0, 0, 0, 0, 3, 1]);
    assert_eq!(
        fs::read(adjacent.with_extension("mca.bak")).unwrap(),
        sample()
    );
}

#[test]
fn unsigned_foreign_tampered_or_oversized_requests_do_nothing() {
    for attack in 0..7 {
        let q = Fixture::fresh();
        let mut issued = q.enqueue();
        let mut row: serde_json::Value =
            serde_json::from_slice(&fs::read(&q.marker).unwrap()).unwrap();
        match attack {
            0 => {
                row.as_object_mut().unwrap().remove("_rustfabric");
            }
            1 => row["batches"][0]["maxChunk"] = serde_json::json!([2, 0]),
            2 => row["batches"][0]["worldPath"] = serde_json::json!(q.temp.path()),
            3 => row["batches"][0]["backup"] = serde_json::json!(false),
            4 => row["batches"][0]["maxChunk"] = serde_json::json!([65536, 0]),
            5 => row["batches"][0]["deletionPredicates"][0]["comparison"] = serde_json::json!(">"),
            _ => {
                fs::write(q.world.join(SECRET), "5".repeat(64)).unwrap();
            }
        }
        let raw = serde_json::to_vec(&row).unwrap();
        fs::write(&q.marker, &raw).unwrap();
        let p = q.profile();
        assert!(p.consume(&mut issued.signer()).is_err());
        assert!(p.enqueue(q.batch(), &mut issued.signer()).is_err());
        assert_eq!(fs::read(&q.marker).unwrap(), raw);
        q.unchanged();
        assert!(!q.backup.exists());
    }
}

#[test]
fn reject_links_replaced_dimensions_and_broken_headers() {
    for attack in 0..6 {
        let q = Fixture::fresh();
        let mut issued = q.enqueue();
        let outside = q.temp.path().join("outside");
        match attack {
            0 => {
                fs::rename(&q.source, &outside).unwrap();
                symlink(&outside, &q.source).unwrap();
            }
            1 => fs::hard_link(&q.source, &outside).unwrap(),
            2 => fs::hard_link(&q.marker, &outside).unwrap(),
            3 => {
                fs::rename(&q.dimension, &outside).unwrap();
                symlink(&outside, &q.dimension).unwrap();
            }
            4 => {
                fs::rename(&q.dimension, &outside).unwrap();
                fs::create_dir_all(q.dimension.join("region")).unwrap();
                fs::write(&q.source, sample()).unwrap();
            }
            _ => {
                fs::write(&q.source, b"short").unwrap();
            }
        }
        assert!(q.profile().consume(&mut issued.signer()).is_err());
        if attack == 5 {
            assert_eq!(fs::read(&q.source).unwrap(), b"short")
        } else {
            q.unchanged()
        }
        assert!(!q.backup.exists());
    }
}

#[test]
fn rollback_previous_regions_if_a_later_exchange_is_denied() {
    let q = Fixture::fresh();
    let mut issued = Issued::default();
    let another = q.source.with_file_name("r.1.0.mca");
    fs::write(&another, sample()).unwrap();
    let mut sel = q.batch();
    sel.max_chunk = Some([32, 0]);
    let p = q.profile();
    p.enqueue(sel, &mut issued.signer()).unwrap();
    let mut calls = 0;
    assert!(
        p.consume_with(&mut issued.signer(), |index| {
            calls += 1;
            if index == 1 {
                assert_eq!(fs::read(&q.source).unwrap()[..4], [0; 4]);
                return Err(Error::other("injected error"));
            }
            Ok(())
        })
        .is_err()
    );
    assert_eq!(calls, 2);
    q.unchanged();
    assert_eq!(fs::read(&another).unwrap(), sample());
    assert_eq!(fs::read(&q.backup).unwrap(), sample());
    assert!(!q.marker.exists());
    assert!(p.enqueue(q.batch(), &mut issued.signer()).is_err());
}

#[test]
fn substituted_region_after_staging_cannot_redirect_writes() {
    let q = Fixture::fresh();
    let mut issued = q.enqueue();
    let outside = q.temp.path().join("outside");
    fs::write(&outside, b"unrelated").unwrap();
    assert!(
        q.profile()
            .consume_with(&mut issued.signer(), |_| {
                fs::rename(&q.source, q.temp.path().join("old")).unwrap();
                symlink(&outside, &q.source)
            })
            .is_err()
    );
    assert_eq!(fs::read(&outside).unwrap(), b"unrelated");
    assert_eq!(fs::read(&q.backup).unwrap(), sample());
}

#[test]
fn claim_is_one_use_even_if_a_preflighted_directory_is_replaced() {
    let q = Fixture::fresh();
    let mut issued = q.enqueue();
    let original = q.dimension.join("region");
    let swapped = q.temp.path().join("retained");
    let mut sign = issued.signer();
    let result = q.profile().consume(&mut |key, body, expected| {
        let approved = sign(key, body, expected)?;
        fs::rename(&original, &swapped)?;
        fs::create_dir(&original)?;
        fs::write(&q.source, sample())?;
        Ok(approved)
    });
    assert!(result.is_err());
    q.unchanged();
    assert_eq!(fs::read(swapped.join("r.0.0.mca")).unwrap(), sample());
    assert!(!q.backup.exists() && !swapped.join("r.0.0.mca.bak").exists());
    assert!(q.profile().consume(&mut sign).is_err());
}

#[test]
fn wrong_server_and_another_configs_request_keep_all_regions() {
    let a = Fixture::fresh();
    let b = Fixture::fresh();
    let mut issued = a.enqueue();
    fs::copy(&a.marker, &b.marker).unwrap();
    fs::copy(a.world.join(SECRET), b.world.join(SECRET)).unwrap();
    assert!(b.profile().consume(&mut issued.signer()).is_err());
    let p = Profile::open(
        files::Dir::config(&b.config).unwrap(),
        &format!("{}\n{}\n", a.world.display(), a.dimension.display()),
    )
    .unwrap();
    assert!(p.consume(&mut issued.signer()).is_err());
    a.unchanged();
    b.unchanged();
    assert!(a.marker.exists() && b.marker.exists());
}

#[test]
fn selection_limits_and_busy_profile_never_issue_a_partial_request() {
    let q = Fixture::fresh();
    let mut issued = Issued::default();
    let profile = q.profile();
    {
        let _lock = profile.config.lock().unwrap();
        assert!(
            q.profile()
                .enqueue(q.batch(), &mut issued.signer())
                .is_err()
        );
    }
    for hi in [[32 * 64, 0], [65536, 0], [-1, 0], [i32::MAX, i32::MAX]] {
        let mut b = q.batch();
        b.max_chunk = Some(hi);
        assert!(profile.enqueue(b, &mut issued.signer()).is_err());
    }
    assert!(!q.marker.exists() && !q.world.join(SECRET).exists());
    let mut b = q.batch();
    b.max_chunk = Some([255, 255]);
    assert_eq!(
        profile.enqueue(b, &mut issued.signer()).unwrap(),
        (LIMIT, LIMIT)
    );
    let prior = fs::read(&q.marker).unwrap();
    assert!(profile.enqueue(q.batch(), &mut issued.signer()).is_err());
    assert_eq!(fs::read(&q.marker).unwrap(), prior);
    q.unchanged();
}
