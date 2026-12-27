// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::{extent::biomes::BiomeVolume, math::BlockVector3 as Point, regions::CuboidRegion};
use std::collections::BTreeMap;

fn packet(rows: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    for row in rows {
        out.extend_from_slice(&(row.len() as u32).to_be_bytes());
        out.extend_from_slice(row);
    }
    out
}

fn sample() -> Schematic {
    let region = CuboidRegion::new(Point::new(-8, 64, 12), Point::new(-7, 64, 12));
    let block = Compound::from([("id".into(), Value::String("minecraft:chest".into()))]);
    let occupant = Compound::from([
        ("id".into(), Value::String("minecraft:marker".into())),
        (
            "Rotation".into(),
            Value::List(vec![Value::Float(17.), Value::Float(-5.)]),
        ),
    ]);
    Schematic {
        region,
        origin: region.min(),
        palette: vec!["minecraft:grass_path".into(), "minecraft:chest".into()],
        cells: vec![0, 1],
        entities: BTreeMap::from([(1, fastnbt::to_bytes(&block).unwrap().into())]),
        occupants: vec![Stored::new(
            [-7.25, 64., 12.],
            [17., -5.],
            fastnbt::to_bytes(&occupant).unwrap().into(),
        )],
        biomes: Some(Arc::new(BiomeVolume {
            palette: ["minecraft:mountains", "minecraft:windswept_hills"]
                .map(|k| Biome::from_key(k).unwrap())
                .into(),
            cells: vec![0, 1],
        })),
    }
}

#[test]
fn data_fixes_follow_palette_order_and_restore_absolute_coordinates() {
    let mut s = sample();
    let mut phases = Vec::new();
    convert(&mut s, |kind, mut bytes| {
        phases.push(kind);
        Ok(match kind {
            Kind::State => {
                assert_eq!(take(&mut bytes).unwrap(), b"minecraft:grass_path");
                packet(&[b"minecraft:dirt_path", take(&mut bytes)?])
            }
            Kind::Biome => packet(&[b"minecraft:windswept_hills".as_slice(); 2]),
            Kind::BlockEntity => {
                let mut data = tag(take(&mut bytes)?)?;
                assert_eq!(data["x"], Value::Int(-7));
                assert_eq!(data["y"], Value::Int(64));
                assert_eq!(data["z"], Value::Int(12));
                data.insert("upgraded".into(), Value::Byte(1));
                packet(&[&fastnbt::to_bytes(&data).unwrap()])
            }
            Kind::Entity => bytes.to_vec(),
        })
    })
    .unwrap();
    assert_eq!(
        phases,
        [Kind::State, Kind::Biome, Kind::BlockEntity, Kind::Entity]
    );
    assert_eq!(s.palette[0], "minecraft:dirt_path");
    assert_eq!(s.cells, [0, 1]);
    let biomes = s.biomes.unwrap();
    assert_eq!(biomes.palette.len(), 1);
    assert_eq!(biomes.cells, [0, 0]);
    let data = tag(&s.entities[&1]).unwrap();
    assert_eq!(data.len(), 2);
    assert_eq!(data["upgraded"], Value::Byte(1));
    assert_eq!(s.occupants[0].raw().0, [-7.25, 64., 12.]);
    assert_eq!(s.occupants[0].raw().1, [17., -5.]);
}

#[test]
fn palette_batches_are_bounded_and_malformed_replies_are_rejected() {
    let mut s = sample();
    s.palette.resize(2 * ROWS + 1, "minecraft:stone".into());
    let mut sizes = Vec::new();
    convert(&mut s, |kind, bytes| {
        if kind == Kind::State {
            let mut rest = bytes;
            let mut count = 0;
            while !rest.is_empty() {
                take(&mut rest)?;
                count += 1;
            }
            sizes.push(count);
        }
        Ok(bytes.to_vec())
    })
    .unwrap();
    assert_eq!(sizes, [ROWS, ROWS, 1]);
    for response in [
        vec![],
        vec![0; 4],
        vec![255; 4],
        packet(&[b"stone"]),
        packet(&[b"s", b"s", b"x"]),
        packet(&[b"s", &[0xff]]),
    ] {
        let mut s = sample();
        assert!(convert(&mut s, |_, _| Ok(response.clone())).is_err());
    }
    for request in [Kind::BlockEntity, Kind::Entity] {
        let mut s = sample();
        assert!(
            convert(&mut s, |k, b| Ok(if k == request {
                packet(&[b"bad"])
            } else {
                b.to_vec()
            }))
            .is_err()
        );
    }
}

#[test]
fn only_older_known_versions_invoke_conversion_after_validation() {
    use super::super::{Compression, DATA_VERSION, GzEncoder, Write, read_with};
    for (format, version, expected) in [
        (1, None, Some(1631)),
        (1, Some(DATA_VERSION), Some(1631)),
        (2, Some(2586), Some(2586)),
        (2, Some(-1), None),
        (2, Some(DATA_VERSION), None),
        (2, Some(DATA_VERSION + 1), None),
    ] {
        let mut data = Compound::from([
            ("Version".into(), Value::Int(format)),
            ("Width".into(), Value::Short(1)),
            ("Length".into(), Value::Short(1)),
            ("Height".into(), Value::Short(1)),
            (
                "Palette".into(),
                Value::Compound(Compound::from([("minecraft:stone".into(), Value::Int(0))])),
            ),
            (
                "BlockData".into(),
                Value::ByteArray(fastnbt::ByteArray::new(vec![0])),
            ),
        ]);
        if let Some(value) = version {
            data.insert("DataVersion".into(), Value::Int(value));
        }
        let mut gz = GzEncoder::new(Vec::new(), Compression::default());
        gz.write_all(&fastnbt::to_bytes(&data).unwrap()).unwrap();
        let data = gz.finish().unwrap();
        let mut fixed = None;
        let result = read_with(&*data, |v, _| {
            fixed = Some(v);
            Ok(())
        });
        assert_eq!(result.is_ok(), version.is_none_or(|v| v <= DATA_VERSION));
        assert_eq!(fixed, expected);
        if expected.is_some() {
            assert!(read_with(&*data, |_, _| Err(invalid())).is_err());
        }
    }
}

#[test]
fn legacy_tiles_are_relative_and_do_not_rewrite_resolved_states() {
    let mut clip = sample();
    let blocks = clip.palette.clone();
    let mut calls = 0;
    let mut transfer = Transfer::new(|kind, mut body: &[u8]| {
        calls += 1;
        assert_eq!(kind, Kind::BlockEntity);
        let frame = body.to_vec();
        let tile = tag(take(&mut body)?)?;
        assert_eq!(tile["x"], Value::Int(1));
        assert_eq!(tile["y"], Value::Int(0));
        assert_eq!(tile["z"], Value::Int(0));
        assert!(body.is_empty());
        Ok(frame)
    });
    let offset = clip.region.min();
    transfer.tiles(&mut clip, Some(offset)).unwrap();
    assert_eq!(calls, 1);
    assert_eq!(clip.palette, blocks);
    let tile = tag(&clip.entities[&1]).unwrap();
    assert_eq!(tile["x"], Value::Int(1));
}

fn old_stand() -> Compound {
    Compound::from([
        ("id".into(), Value::String("ArmorStand".into())),
        (
            "Pos".into(),
            Value::List([0.5, 2., 4.25].map(Value::Double).into()),
        ),
        (
            "Rotation".into(),
            Value::List([10., -4.].map(Value::Float).into()),
        ),
        (
            "Tags".into(),
            Value::List(vec![Value::String("fixture".into())]),
        ),
    ])
}

#[test]
fn legacy_entity_uses_converted_pose_and_preserves_embedded_data() {
    use super::super::occupants;
    let mut clip = sample();
    clip.occupants =
        occupants::alpha(Some(Value::List(vec![Value::Compound(old_stand())]))).unwrap();
    assert_eq!(clip.occupants[0].raw().0, [0.5, 2., 4.25]);
    let mut transfer = Transfer::new(|kind, mut rows: &[u8]| {
        assert_eq!(kind, Kind::Entity);
        let mut entity = tag(take(&mut rows)?)?;
        assert_eq!(entity, old_stand());
        assert!(rows.is_empty());
        entity.insert("id".into(), Value::String("minecraft:armor_stand".into()));
        entity.insert(
            "Pos".into(),
            Value::List([-7.5, 64., 12.25].map(Value::Double).into()),
        );
        entity.insert(
            "Rotation".into(),
            Value::List([15., 45.].map(Value::Float).into()),
        );
        Ok(packet(&[&fastnbt::to_bytes(&entity).unwrap()]))
    });
    transfer.entities(&mut clip, true).unwrap();
    let (pos, angle, _) = clip.occupants[0].raw();
    assert_eq!(pos, [-7.5, 64., 12.25]);
    assert_eq!(angle, [15., 45.]);
    for relative in [false, true] {
        let origin = relative.then_some(clip.region.min());
        let saved = occupants::encode(&clip.occupants, origin).unwrap();
        let restored = occupants::decode(Some(saved), origin).unwrap();
        let (coords, orientation, data) = restored[0].raw();
        assert_eq!((coords, orientation), (pos, angle));
        let data = tag(data).unwrap();
        assert_eq!(data["id"].as_str(), Some("minecraft:armor_stand"));
        assert_eq!(data["Tags"], old_stand()["Tags"]);
        assert_eq!(data.contains_key("Pos"), relative);
    }
}

#[test]
fn bad_entity_before_or_after_the_fixer_rejects_the_import() {
    use super::super::occupants;
    let mut clip = sample();
    let alpha = || Some(Value::List(vec![Value::Compound(old_stand())]));
    for (field, value) in [
        ("id", Value::String("".into())),
        ("Pos", Value::List(vec![Value::Double(f64::NAN); 3])),
        (
            "Pos",
            Value::List(vec![Value::Double(f64::from(i32::MAX) + 1.); 3]),
        ),
        (
            "Rotation",
            Value::List(vec![Value::Float(f32::INFINITY); 2]),
        ),
    ] {
        let mut invalid_row = old_stand();
        invalid_row.insert("id".into(), Value::String("minecraft:armor_stand".into()));
        invalid_row.insert(field.into(), value);
        assert!(
            occupants::alpha(Some(Value::List(vec![Value::Compound(
                invalid_row.clone()
            )])))
            .is_err()
        );
        clip.occupants = occupants::alpha(alpha()).unwrap();
        let mut transfer =
            Transfer::new(|_, _: &[u8]| Ok(packet(&[&fastnbt::to_bytes(&invalid_row).unwrap()])));
        assert!(transfer.entities(&mut clip, true).is_err());
    }
    clip.occupants = occupants::alpha(alpha()).unwrap();
    // A stale unnamespaced ID is invalid after conversion.
    let mut unchanged = Transfer::new(|_, rows: &[u8]| Ok(rows.to_vec()));
    assert!(unchanged.entities(&mut clip, true).is_err());
}
