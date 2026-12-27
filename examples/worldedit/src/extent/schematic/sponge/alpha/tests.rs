// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use fastnbt::ByteArray;

fn tags() -> Compound {
    Compound::from([
        ("Materials".into(), Value::String("Alpha".into())),
        ("Width".into(), Value::Short(3)),
        ("Height".into(), Value::Short(1)),
        ("Length".into(), Value::Short(1)),
        (
            "Blocks".into(),
            Value::ByteArray(ByteArray::new(vec![1, 2, -1])),
        ),
        (
            "AddBlocks".into(),
            Value::ByteArray(ByteArray::new(vec![-15])),
        ),
        (
            "Data".into(),
            Value::ByteArray(ByteArray::new(vec![0, 15, -1])),
        ),
    ])
}

#[test]
fn nibble_order_odd_lengths_signed_metadata_and_fallbacks() {
    let mut pages = vec![];
    let data = read(tags(), |keys| {
        pages.push(keys.to_vec());
        Ok(if pages.len() == 1 {
            "custom:first\n\ncustom:last\n"
        } else {
            "custom:default\n"
        }
        .to_owned())
    })
    .unwrap();
    assert_eq!(
        pages,
        [vec![[257, 0], [3842, 15], [255, -1]], vec![[3842, 0]]]
    );
    assert_eq!(data.origin, Point::ZERO);
    assert_eq!(data.cells, [0, 1, 2]);
    assert_eq!(
        data.palette,
        ["custom:first", "custom:default", "custom:last"]
    );
}

#[test]
fn legacy_origins_are_minima_not_placement_points() {
    let mut t = tags();
    for (name, n) in [
        ("WEOriginX", -5),
        ("WEOriginY", 63),
        ("WEOriginZ", 9),
        ("WEOffsetX", -2),
        ("WEOffsetY", 3),
        ("WEOffsetZ", -7),
    ] {
        t.insert(name.into(), Value::Int(n));
    }
    let (r, p) = bounds(&t).unwrap();
    assert_eq!(r.min(), Point::new(-5, 63, 9));
    assert_eq!(r.max(), Point::new(-3, 63, 9));
    assert_eq!(p, Point::new(-3, 60, 16));
    t.insert("WEOriginX".into(), Value::Int(i32::MAX));
    assert!(bounds(&t).is_err());
    t.remove("WEOffsetY");
    assert_eq!(bounds(&t).unwrap().0.min(), Point::ZERO);
}

#[test]
fn invalid_or_partial_import_never_requests_the_registry() {
    for (name, value) in [
        ("Width", Value::Short(-1)),
        ("Height", Value::Short(0)),
        ("Length", Value::Int(4)),
        ("Blocks", Value::ByteArray(ByteArray::new(vec![1, 2]))),
        ("Data", Value::ByteArray(ByteArray::new(vec![0, 0, 0, 0]))),
        ("AddBlocks", Value::ByteArray(ByteArray::new(vec![1, 2, 3]))),
        ("Materials", Value::String("Classic".into())),
        (
            "Entities",
            Value::List(vec![Value::Compound(Compound::new())]),
        ),
        (
            "TileEntities",
            Value::List(vec![Value::Compound(Compound::new())]),
        ),
    ] {
        let mut t = tags();
        t.insert(name.into(), value);
        assert!(read(t, |_| panic!("unexpected lookup for {name}")).is_err());
    }
    let mut t = tags();
    t.insert("Width".into(), Value::Short(i16::MAX));
    t.insert("Length".into(), Value::Short(i16::MAX));
    assert!(read(t, |_| panic!("unbounded lookup")).is_err());
}

#[test]
fn palette_caches_states_and_fallback_keys_and_checks_frame_lengths() {
    let mut t = tags();
    t.remove("AddBlocks");
    t.insert(
        "Blocks".into(),
        Value::ByteArray(ByteArray::new(vec![1, 1, 1])),
    );
    t.insert(
        "Data".into(),
        Value::ByteArray(ByteArray::new(vec![12, 12, 13])),
    );
    let mut calls = vec![];
    let clip = read(t, |ids| {
        calls.push(ids.to_vec());
        Ok(if ids.len() == 2 {
            "\n\n"
        } else {
            "minecraft:stone\n"
        }
        .into())
    })
    .unwrap();
    assert_eq!(calls, [vec![[1, 12], [1, 13]], vec![[1, 0]]]);
    assert_eq!(clip.cells, [0, 0, 1]);
    assert_eq!(clip.palette, ["minecraft:stone", "minecraft:stone"]);
    for raw in ["", "\n", "minecraft:stone", "one\ntwo\n"] {
        assert!(resolve(&[[1, 0]], |_| Ok(raw.into())).is_err());
    }
    let mut sizes = vec![];
    assert_eq!(
        resolve(&[[1, 0]; 2049], |ids| {
            sizes.push(ids.len());
            Ok("minecraft:stone\n".repeat(ids.len()))
        })
        .unwrap()
        .len(),
        2049
    );
    assert_eq!(sizes, [1024, 1024, 1]);
}
