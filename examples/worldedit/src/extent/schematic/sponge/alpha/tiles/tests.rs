// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use super::super::super::Point;
use super::*;

fn tile(id: &str, x: i32, y: i32, z: i32) -> Compound {
    Compound::from([
        ("id".into(), Value::String(id.to_owned())),
        ("x".into(), Value::Int(x)),
        ("y".into(), Value::Int(y)),
        ("z".into(), Value::Int(z)),
    ])
}

#[test]
fn tile_indices_are_relative_even_at_coordinate_extrema() {
    let r = CuboidRegion::new(
        Point::new(i32::MAX - 1, -42, -7),
        Point::new(i32::MAX, -41, -5),
    );
    let last = Value::Compound(tile("Chest", 1, 1, 2));
    let records = read(Some(Value::List(vec![last.clone()])), r).unwrap();
    assert_eq!(
        records[&11],
        Compound::from([("id".into(), Value::String("Chest".into()))])
    );
    assert!(read(Some(Value::List(vec![last.clone(), last])), r).is_err());
    for [x, y, z] in [
        [2, 0, 0],
        [0, 2, 0],
        [0, 0, 3],
        [-1, 0, 1],
        [i32::MAX, 1, 2],
    ] {
        assert!(
            read(
                Some(Value::List(vec![Value::Compound(tile("Chest", x, y, z))])),
                r
            )
            .is_err()
        );
    }
    for bad in ["", "bad\0id"] {
        assert!(
            read(
                Some(Value::List(vec![Value::Compound(tile(bad, 0, 0, 0))])),
                r
            )
            .is_err()
        );
    }
}

fn changed(state: &str, data: &mut Compound) -> String {
    let Change::Replace(name) = legacy::convert(state, data, &HashMap::new()).unwrap() else {
        panic!("no replacement for {state}")
    };
    name
}

#[test]
fn legacy_bed_and_banner_use_opposite_dye_numbering() {
    let mut tag = tile("Banner", 0, 0, 0);
    tag.insert("Base".into(), Value::Int(1));
    let pattern = Compound::from([
        ("Color".into(), Value::Int(4)),
        ("Pattern".into(), Value::String("bs".into())),
    ]);
    tag.insert(
        "Patterns".into(),
        Value::List(vec![Value::Compound(pattern)]),
    );
    assert_eq!(
        changed("minecraft:white_wall_banner[facing=east]", &mut tag),
        "minecraft:red_wall_banner[facing=east]"
    );
    assert_eq!(tag["id"], Value::String("banner".into()));
    assert!(!tag.contains_key("Base"));
    let Value::List(rows) = &tag["Patterns"] else {
        panic!()
    };
    let Value::Compound(p) = &rows[0] else {
        panic!()
    };
    assert_eq!(p["Color"], Value::Int(11));
    assert_eq!(p["Pattern"], Value::String("bs".into()));

    let mut tag = tile("minecraft:bed", 1, 0, 0);
    tag.insert("color".into(), Value::Int(1));
    assert_eq!(
        changed(
            "minecraft:red_bed[part=head,facing=south,occupied=true]",
            &mut tag
        ),
        "minecraft:orange_bed[facing=south,occupied=false,part=head]"
    );
    assert!(!tag.contains_key("color"));
}

#[test]
fn wall_and_standing_heads_copy_different_properties() {
    for (old, new) in [
        (
            "minecraft:skeleton_skull[rotation=2]",
            "minecraft:creeper_head[rotation=14]",
        ),
        (
            "minecraft:skeleton_wall_skull[facing=north]",
            "minecraft:creeper_wall_head[facing=north]",
        ),
    ] {
        let mut tag = tile("Skull", 0, 0, 0);
        tag.insert("SkullType".into(), Value::Byte(4));
        tag.insert("Rot".into(), Value::Byte(14));
        assert_eq!(changed(old, &mut tag), new);
        assert!(!tag.contains_key("Rot") && !tag.contains_key("SkullType"));
    }
}

#[test]
fn legacy_signs_keep_json_objects_and_quote_plain_text() {
    let mut tag = tile("Sign", 0, 0, 0);
    let fields = [
        ("Text1", "Line \"1\""),
        ("Text2", r#"{"text":"Ü"}"#),
        ("Text3", "{not an object"),
        ("Text4", ""),
    ];
    for (k, v) in fields {
        tag.insert(k.into(), Value::String(v.into()));
    }
    assert!(matches!(
        legacy::convert("minecraft:oak_sign[rotation=4]", &mut tag, &HashMap::new()).unwrap(),
        Change::Keep
    ));
    for (k, v) in fields {
        let json: serde_json::Value = serde_json::from_str(tag[k].as_str().unwrap()).unwrap();
        assert_eq!(json["text"], if k == "Text2" { "Ü" } else { v });
    }
}

#[test]
fn plant_metadata_resolves_once_and_notes_retain_their_export_record() {
    let region = CuboidRegion::new(Point::ZERO, Point::new(3, 0, 0));
    let mut clip = Schematic {
        region,
        origin: Point::ZERO,
        cells: vec![0, 1, 0, 0],
        palette: vec![
            "minecraft:flower_pot".into(),
            "minecraft:note_block[instrument=bell,note=0,powered=false]".into(),
        ],
        entities: Default::default(),
        occupants: vec![],
        biomes: None,
    };
    let mut pot = tile("FlowerPot", 0, 0, 0);
    pot.insert("Item".into(), Value::String("minecraft:red_flower".into()));
    pot.insert("Data".into(), Value::Int(1));
    let mut note = tile("Music", 1, 0, 0);
    note.insert("note".into(), Value::Byte(17));
    let mut other = pot.clone();
    other.insert("x".into(), Value::Int(2));
    let raw = Value::List(vec![
        Value::Compound(pot),
        Value::Compound(note),
        Value::Compound(other),
    ]);
    let records = read(Some(raw), region).unwrap();
    let mut calls = 0;
    apply(&mut clip, records, |ids| {
        calls += 1;
        assert_eq!(ids, [[38, 1]]);
        Ok("minecraft:blue_orchid\n".into())
    })
    .unwrap();
    assert_eq!(calls, 1);
    assert_eq!(clip.entities.len(), 1);
    let tag: Compound = fastnbt::from_bytes(&clip.entities[&1]).unwrap();
    assert_eq!(tag["id"], Value::String("note_block".into()));
    assert_eq!(tag["note"], Value::Byte(17));
    assert_eq!(clip.cells, [2, 3, 2, 0]);
    assert_eq!(clip.palette[2], "minecraft:potted_blue_orchid");
    assert_eq!(
        clip.palette[3],
        "minecraft:note_block[note=17,instrument=bell,powered=false]"
    );
    let mut invalid_note = tile("Music", 0, 0, 0);
    invalid_note.insert("note".into(), Value::Byte(99));
    assert!(legacy::convert("minecraft:note_block", &mut invalid_note, &HashMap::new()).is_err());
}
