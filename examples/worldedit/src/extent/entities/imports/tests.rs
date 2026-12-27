// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::{extent::entities::Stored, regions::CuboidRegion};
use fabric::server::blocks::StateId;
use fastnbt::Value;
use std::collections::HashMap;

type Tag = HashMap<String, Value>;

fn entity(kind: &str) -> Tag {
    HashMap::from([
        ("id".into(), Value::String(kind.into())),
        ("UUIDMost".into(), Value::Long(1234)),
        (
            "UUID".into(),
            Value::IntArray(fastnbt::IntArray::new(vec![0; 4])),
        ),
    ])
}

fn group(mut root: Tag, child: Tag) -> Tag {
    root.insert(
        "Passengers".into(),
        Value::List(vec![Value::Compound(child)]),
    );
    root
}

fn data(tag: &Tag) -> BlockArrayClipboard {
    let origin = Point::new(0, 1, 0);
    let bytes = fastnbt::to_bytes(tag).unwrap();
    BlockArrayClipboard {
        selection: CuboidRegion::new(origin, origin).into(),
        origin,
        states: vec![StateId::from_raw(1).unwrap()],
        biomes: None,
        entities: Default::default(),
        occupants: Vec::new(),
        stored: vec![Stored::new([0.5, 1.25, 0.5], [15., -2.], bytes.into())],
    }
}

#[test]
fn bind_sanitizes_root_and_riders_without_rewriting_import() {
    let mut board = data(&group(
        entity("minecraft:minecart"),
        entity("minecraft:armor_stand"),
    ));
    let keep = board.stored[0].raw().2.to_vec();
    assert!(board.entities_for_paste(false).unwrap().rows.is_empty());
    let plan = board.entities_for_paste(true).unwrap();
    assert_eq!(plan.registry, "eminecraft:armor_stand\neminecraft:minecart");
    assert_eq!(plan.rows.len(), 1);
    let row = &plan.rows[0];
    assert!(row.key.is_none() && row.riders.is_empty());
    assert_eq!(row.rider_count, 1);
    let tag: Tag = fastnbt::from_bytes(&row.tag).unwrap();
    let Value::List(riders) = &tag["Passengers"] else {
        panic!()
    };
    let Value::Compound(child) = &riders[0] else {
        panic!()
    };
    for clean in [&tag, child] {
        assert!(!clean.contains_key("UUIDMost") && !clean.contains_key("UUID"));
    }
    assert_eq!(board.stored[0].raw().2, keep);
    board.stored.clear();
    let to = Point::new(10, 20, 30);
    let changes = Changes::paste(&plan.rows, board.origin, to, Transform::default()).unwrap();
    assert_eq!(changes.rows[0].position, [10.5, 20.25, 30.5]);
    assert_eq!(changes.rows[0].rider_count, 1);
}

#[test]
fn root_selection_filters_placement_but_never_bypasses_validation() {
    let mut board = data(&entity("minecraft:marker"));
    board.stored[0].0.position[0] = -0.01;
    let plan = board.entities_for_paste(true).unwrap();
    assert!(plan.rows.is_empty());
    assert_eq!(plan.registry, "eminecraft:marker");
    let mut bad = data(&group(
        entity("minecraft:minecart"),
        entity("minecraft:player"),
    ));
    bad.stored[0].0.position[0] = 1.;
    board.stored.extend(bad.stored);
    assert!(board.entities_for_paste(true).is_err());
    assert!(board.entities_for_paste(false).is_ok());
}

#[test]
fn imported_items_require_a_simple_stack_and_registered_type() {
    let mut tag = entity("minecraft:item");
    assert!(data(&tag).entities_for_paste(true).is_err());
    let mut stack = HashMap::from([
        ("id".into(), Value::String("minecraft:stone".into())),
        ("count".into(), Value::Int(1)),
    ]);
    tag.insert("Item".into(), Value::Compound(stack.clone()));
    assert_eq!(
        data(&tag).entities_for_paste(true).unwrap().registry,
        "eminecraft:item\niminecraft:stone"
    );
    for key in [
        "minecraft:entity_data",
        "entity_data",
        "minecraft:container",
        "command",
        "click_event",
    ] {
        stack.insert(
            "components".into(),
            Value::Compound(HashMap::from([(key.into(), Value::Compound(Tag::new()))])),
        );
        tag.insert("Item".into(), Value::Compound(stack.clone()));
        assert!(data(&tag).entities_for_paste(true).is_err(), "{key}");
    }
    stack.remove("components");
    stack.insert("count".into(), Value::Int(0));
    tag.insert("Item".into(), Value::Compound(stack));
    assert!(data(&tag).entities_for_paste(true).is_err());
}

#[test]
fn reject_bad_types_and_malformed_pose_before_opening_an_edit() {
    for kind in [
        "minecraft:",
        "mod:marker",
        "minecraft:Player",
        "minecraft:marker\neminecraft:stone",
        "minecraft:player",
    ] {
        assert!(data(&entity(kind)).entities_for_paste(true).is_err());
    }
    for (k, v) in [
        ("Passengers", Value::String("wrong".into())),
        ("Passengers", Value::List(vec![Value::Int(2)])),
        ("Riding", Value::Compound(entity("minecraft:minecart"))),
        ("Pos", Value::List(vec![Value::Double(30_000_001.); 3])),
        ("Motion", Value::List(vec![Value::Double(f64::NAN); 3])),
        (
            "Rotation",
            Value::List(vec![Value::Float(f32::INFINITY); 2]),
        ),
        ("Command", Value::String(String::new())),
        ("SpawnData", Value::Compound(Tag::new())),
    ] {
        let mut root = entity("minecraft:armor_stand");
        root.insert(k.into(), v);
        assert!(data(&root).entities_for_paste(true).is_err(), "{k}");
    }
}

#[test]
fn imported_member_budget_includes_unselected_roots_and_passengers() {
    let mut board = data(&group(
        entity("minecraft:minecart"),
        entity("minecraft:armor_stand"),
    ));
    board.stored.resize(MAX_COUNT / 2, board.stored[0].clone());
    assert_eq!(
        board.entities_for_paste(true).unwrap().rows.len(),
        MAX_COUNT / 2
    );
    board.stored[0].0.position[0] = 1.;
    board.stored.push(board.stored[0].clone());
    assert!(board.entities_for_paste(true).is_err());
}

#[test]
fn import_budgets_cover_the_complete_file_before_edit() {
    let mut board = data(&entity("minecraft:marker"));
    board.stored[0].0.tag = vec![0; BUDGET + 1].into();
    assert!(board.entities_for_paste(true).is_err());
    let mut tag = entity("minecraft:marker");
    tag.insert("data".into(), Value::List(vec![Value::Int(0); 65_536]));
    assert!(data(&tag).entities_for_paste(true).is_err());
    let mut tag = entity("minecraft:marker");
    tag.insert(
        "data".into(),
        Value::ByteArray(fastnbt::ByteArray::new(vec![0; BUDGET / 2])),
    );
    let mut board = data(&tag);
    board.stored.push(board.stored[0].clone());
    assert!(board.entities_for_paste(true).is_err());
}

#[test]
fn stored_pose_is_not_recovered_from_a_stale_id_or_untyped_tag() {
    let mut board = data(&entity("minecraft:marker"));
    let row = &mut board.stored[0].0;
    row.key = Some([4; 20]);
    row.riders = Box::new([[8; 20]]);
    row.rider_count = 1;
    row.incomplete = true;
    let prepared = board.entities_for_paste(true).unwrap();
    assert_eq!(prepared.rows[0].rider_count, 0);
    assert!(prepared.rows[0].key.is_none());
    assert!(prepared.rows[0].riders.is_empty());
    assert!(!prepared.rows[0].incomplete);
    board.stored[0].0.position[1] = f64::INFINITY;
    assert!(board.entities_for_paste(true).is_err());
}
