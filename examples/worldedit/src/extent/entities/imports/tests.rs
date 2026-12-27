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
    assert_eq!(plan.registry, "dminecraft:armor_stand\ndminecraft:minecart");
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
    assert_eq!(plan.registry, "dminecraft:marker");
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
        "dminecraft:item\niminecraft:stone"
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

#[test]
fn ordinary_monsters_require_exact_registry_category_even_as_passengers() {
    for path in [
        "zombie",
        "skeleton",
        "zombified_piglin",
        "husk",
        "spider",
        "parched",
        "wither_skeleton",
        "guardian",
        "endermite",
        "camel_husk",
        "zombie_nautilus",
    ] {
        let id = format!("minecraft:{path}");
        let board = data(&group(entity("minecraft:minecart"), entity(&id)));
        let plan = board.entities_for_paste(true).unwrap();
        assert_eq!(plan.registry, format!("dminecraft:minecart\nm{id}"));
        assert_eq!(plan.rows[0].rider_count, 1);
    }
    for path in [
        "creeper",
        "ender_dragon",
        "wither",
        "zombie_dummy",
        "tnt",
        "command_block_minecart",
        "hopper_minecart",
        "unknown_chest_boat",
        "spawner_minecart",
        "arrow",
    ] {
        // Only the live registry can classify an unknown name. No
        // permission for a MISC entity or monster is granted by default.
        assert_eq!(types::kind(path), 'e');
    }
}

#[test]
fn block_display_state_is_not_an_item_component_or_block_entity() {
    let mut tag = entity("minecraft:block_display");
    let mut state = Tag::from([
        ("Name".into(), Value::String("minecraft:oak_log".into())),
        (
            "Properties".into(),
            Value::Compound(Tag::from([("axis".into(), Value::String("x".into()))])),
        ),
    ]);
    tag.insert("block_state".into(), Value::Compound(state.clone()));
    let board = data(&tag);
    let plan = board.entities_for_paste(true).unwrap();
    assert_eq!(
        plan.registry,
        "bminecraft:oak_log\ndminecraft:block_display"
    );
    let clean: Tag = fastnbt::from_bytes(&plan.rows[0].tag).unwrap();
    assert_eq!(clean["block_state"], tag["block_state"]);

    state.insert("Command".into(), Value::String(String::new()));
    tag.insert("block_state".into(), Value::Compound(state));
    assert!(data(&tag).entities_for_paste(true).is_err());
    let mut marker = entity("minecraft:marker");
    marker.insert("block_state".into(), clean["block_state"].clone());
    assert!(data(&marker).entities_for_paste(true).is_err());
}

#[test]
fn display_validation_descends_into_items_and_text() {
    let mut tag = entity("minecraft:item_display");
    let mut item = Tag::from([("id".into(), Value::String("minecraft:stone".into()))]);
    tag.insert("item".into(), Value::Compound(item.clone()));
    assert_eq!(
        data(&tag).entities_for_paste(true).unwrap().registry,
        "dminecraft:item_display\niminecraft:stone"
    );
    item.insert(
        "components".into(),
        Value::Compound(Tag::from([(
            "minecraft:entity_data".into(),
            Value::Compound(Tag::new()),
        )])),
    );
    tag.insert("item".into(), Value::Compound(item));
    assert!(data(&tag).entities_for_paste(true).is_err());
    let mut text = entity("minecraft:text_display");
    text.insert("text".into(), Value::String("Hello".into()));
    text.insert("view_range".into(), Value::Float(1.));
    assert!(data(&text).entities_for_paste(true).is_ok());
    text.insert(
        "text".into(),
        Value::Compound(Tag::from([(
            "click_event".into(),
            Value::Compound(Tag::new()),
        )])),
    );
    assert!(data(&text).entities_for_paste(true).is_err());
    let mut interaction = entity("minecraft:interaction");
    interaction.insert("width".into(), Value::Float(1.));
    assert!(data(&interaction).entities_for_paste(true).is_ok());
    interaction.insert("attack".into(), Value::Compound(Tag::new()));
    assert!(data(&interaction).entities_for_paste(true).is_err());
}

#[test]
fn display_bounds_are_checked_before_a_brush_can_be_installed() {
    let mut tag = entity("minecraft:block_display");
    for n in [f32::NAN, -1., 256.01, f32::INFINITY] {
        tag.insert("width".into(), Value::Float(n));
        assert!(data(&tag).entities_for_paste(true).is_err());
    }
    tag.insert("width".into(), Value::Float(256.));
    assert!(data(&tag).entities_for_paste(true).is_ok());
}

fn stack_at(name: &str, slot: i8) -> Tag {
    Tag::from([
        ("id".into(), Value::String(name.into())),
        ("Slot".into(), Value::Byte(slot)),
    ])
}

#[test]
fn chest_inventory_uses_registered_items_and_preserves_original_slots() {
    for path in [
        "oak_chest_boat",
        "poplar_chest_boat",
        "bamboo_chest_raft",
        "chest_minecart",
    ] {
        let id = format!("minecraft:{path}");
        let mut vehicle = entity(&id);
        let mut first = stack_at("minecraft:stone", 0);
        first.remove("Slot");
        let mut last = stack_at("minecraft:dirt", 26);
        last.insert("count".into(), Value::Int(3));
        vehicle.insert(
            "Items".into(),
            Value::List(vec![Value::Compound(first), Value::Compound(last)]),
        );
        let board = data(&vehicle);
        let plan = board.entities_for_paste(true).unwrap();
        assert_eq!(
            plan.registry,
            format!("d{id}\niminecraft:dirt\niminecraft:stone")
        );
        let saved: Tag = fastnbt::from_bytes(&plan.rows[0].tag).unwrap();
        assert_eq!(saved["Items"], vehicle["Items"]);
        assert!(!saved.contains_key("UUID"));
        let all = (0..27)
            .map(|slot| Value::Compound(stack_at("minecraft:stone", slot)))
            .collect();
        vehicle.insert("Items".into(), Value::List(all));
        let board = data(&vehicle);
        assert_eq!(
            board.entities_for_paste(true).unwrap().registry,
            format!("d{id}\niminecraft:stone")
        );
    }
}

#[test]
fn chest_slots_and_nested_item_fields_are_checked_before_any_edit() {
    let stone = || stack_at("minecraft:stone", 1);
    let mut active = stone();
    active.insert(
        "components".into(),
        Value::Compound(Tag::from([(
            "minecraft:entity_data".into(),
            Value::Compound(Tag::new()),
        )])),
    );
    let mut excessive = stone();
    excessive.insert("count".into(), Value::Int(100));
    let mut unknown = stone();
    unknown.insert("tag".into(), Value::Compound(Tag::new()));
    for items in [
        vec![active],
        vec![excessive],
        vec![unknown],
        vec![Tag::new()],
        vec![stone(), stone()],
        vec![stack_at("minecraft:dirt", 27)],
        vec![stack_at("minecraft:stone", -1)],
        vec![stack_at("custom:stone", 0)],
        vec![stone(); 28],
    ] {
        let mut vehicle = entity("minecraft:chest_minecart");
        vehicle.insert(
            "Items".into(),
            Value::List(items.into_iter().map(Value::Compound).collect()),
        );
        let board = data(&group(entity("minecraft:oak_boat"), vehicle));
        assert!(board.entities_for_paste(true).is_err());
        assert!(board.entities_for_paste(false).is_ok());
    }
    for key in ["LootTable", "LootTableSeed", "Items"] {
        let mut vehicle = entity("minecraft:oak_chest_boat");
        vehicle.insert(key.into(), Value::String("invalid".into()));
        assert!(data(&vehicle).entities_for_paste(true).is_err());
    }
}

fn village_member() -> Tag {
    let goods = |path: &str| {
        Value::Compound(Tag::from([(
            "id".into(),
            Value::String(format!("minecraft:{path}")),
        )]))
    };
    let offer = Value::Compound(Tag::from([
        ("buy".into(), goods("wheat")),
        ("buyB".into(), goods("writable_book")),
        ("sell".into(), goods("emerald")),
    ]));
    let mut row = entity("minecraft:villager");
    row.insert(
        "VillagerData".into(),
        Value::Compound(Tag::from([
            (
                "profession".into(),
                Value::String("minecraft:farmer".into()),
            ),
            ("type".into(), Value::String("minecraft:plains".into())),
            ("level".into(), Value::Int(4)),
        ])),
    );
    row.insert(
        "Offers".into(),
        Value::Compound(Tag::from([("Recipes".into(), Value::List(vec![offer]))])),
    );
    row.insert("Inventory".into(), Value::List(vec![goods("carrot"); 8]));
    row.insert("Gossips".into(), Value::List(Vec::new()));
    row.insert(
        "Brain".into(),
        Value::Compound(Tag::from([(
            "memories".into(),
            Value::Compound(Tag::new()),
        )])),
    );
    row
}

#[test]
fn villages_check_every_item_including_default_costs_and_nested_passengers() {
    let root = group(entity("minecraft:iron_golem"), village_member());
    let board = data(&root);
    let keep = board.stored[0].raw().2.to_vec();
    let plan = board.entities_for_paste(true).unwrap();
    assert_eq!(
        plan.registry,
        "dminecraft:iron_golem\ndminecraft:villager\niminecraft:carrot\niminecraft:emerald\niminecraft:wheat\niminecraft:writable_book\npminecraft:farmer\nvminecraft:plains"
    );
    let tag: Tag = fastnbt::from_bytes(&plan.rows[0].tag).unwrap();
    let Value::List(riders) = &tag["Passengers"] else {
        panic!()
    };
    let Value::Compound(rider) = &riders[0] else {
        panic!()
    };
    for key in ["Offers", "VillagerData", "Inventory"] {
        assert_eq!(&rider[key], &village_member()[key]);
    }
    assert!(!rider.contains_key("UUID"));
    assert_eq!(board.stored[0].raw().2, keep);
}

#[test]
fn stale_world_references_and_invalid_trades_reject_whole_group_before_paste() {
    let bag = Value::Compound(Tag::from([(
        "id".into(),
        Value::String("minecraft:wheat".into()),
    )]));
    let trade = |key: &str, value: Value| {
        let mut fields = Tag::from([("buy".into(), bag.clone()), ("sell".into(), bag.clone())]);
        fields.insert(key.into(), value);
        Value::Compound(fields)
    };
    let offers =
        |trades: Vec<_>| Value::Compound(Tag::from([("Recipes".into(), Value::List(trades))]));
    let memories = |key: &str| {
        Value::Compound(Tag::from([(
            "memories".into(),
            Value::Compound(Tag::from([(key.into(), Value::Compound(Tag::new()))])),
        )]))
    };
    let mut danger = stack_at("minecraft:stone", 0);
    danger.insert(
        "components".into(),
        Value::Compound(Tag::from([(
            "minecraft:entity_data".into(),
            Value::Compound(Tag::new()),
        )])),
    );
    for (key, value) in [
        ("Gossips", Value::List(vec![Value::Compound(Tag::new())])),
        (
            "sleeping_pos",
            Value::IntArray(fastnbt::IntArray::new(vec![1, 2, 3])),
        ),
        ("Brain", memories("minecraft:home")),
        ("Brain", memories("job_site")),
        ("Brain", Value::String("bad".into())),
        (
            "VillagerData",
            Value::Compound(Tag::from([(
                "profession".into(),
                Value::String("unknown:test".into()),
            )])),
        ),
        (
            "VillagerData",
            Value::Compound(Tag::from([("level".into(), Value::Int(6))])),
        ),
        ("Inventory", Value::List(vec![bag.clone(); 9])),
        ("Inventory", Value::List(vec![Value::Compound(Tag::new())])),
        ("Offers", offers(vec![Value::Compound(Tag::new())])),
        ("Offers", offers(vec![trade("buy", Value::Int(1))])),
        (
            "Offers",
            offers(vec![trade("sell", Value::Compound(danger))]),
        ),
        (
            "Offers",
            offers(vec![trade("buyB", Value::Compound(Tag::new()))]),
        ),
        ("Offers", offers(vec![trade("buyB", bag.clone()); 129])),
        ("Offers", offers(vec![trade("xp", Value::Int(-1))])),
    ] {
        let mut villager = village_member();
        villager.insert(key.into(), value);
        let board = data(&group(entity("minecraft:minecart"), villager));
        assert!(board.entities_for_paste(false).unwrap().rows.is_empty());
        assert!(board.entities_for_paste(true).is_err(), "{key}");
    }
    let mut golem = entity("minecraft:iron_golem");
    golem.insert(
        "angry_at".into(),
        Value::IntArray(fastnbt::IntArray::new(vec![0; 4])),
    );
    assert!(data(&golem).entities_for_paste(true).is_err());
}

#[test]
fn decoration_imports_keep_data_and_use_live_registry_categories() {
    let mut mannequin = entity("minecraft:mannequin");
    mannequin.insert("profile".into(), Value::Compound(Tag::new()));
    mannequin.insert("pose".into(), Value::String("crouching".into()));
    let mut cart = entity("minecraft:furnace_minecart");
    cart.insert("PushX".into(), Value::Double(-10.0));
    cart.insert("PushZ".into(), Value::Double(0.5));
    cart.insert("Fuel".into(), Value::Short(32000));
    let board = data(&group(cart, mannequin));
    let plan = board.entities_for_paste(true).unwrap();
    assert_eq!(
        plan.registry,
        "dminecraft:furnace_minecart\ndminecraft:mannequin"
    );
    let loaded: Tag = fastnbt::from_bytes(&plan.rows[0].tag).unwrap();
    assert_eq!(loaded["Fuel"], Value::Short(32000));
    let Value::List(rows) = &loaded["Passengers"] else {
        panic!()
    };
    let Value::Compound(passenger) = &rows[0] else {
        panic!()
    };
    assert!(!passenger.contains_key("UUID"));
    assert_eq!(passenger["pose"].as_str(), Some("crouching"));
    let mut cushion = entity("minecraft:cushion");
    cushion.insert("color".into(), Value::String("light_blue".into()));
    assert_eq!(
        data(&cushion).entities_for_paste(true).unwrap().registry,
        "dminecraft:cushion"
    );
    assert_eq!(
        data(&entity("minecraft:zombie_horse"))
            .entities_for_paste(true)
            .unwrap()
            .registry,
        "mminecraft:zombie_horse"
    );
}
#[test]
fn active_profile_owner_and_oversized_motion_rejected_even_in_riders() {
    for (kind, key, value) in [
        ("mannequin", "profile", Value::String("player".into())),
        (
            "mannequin",
            "profile",
            Value::Compound(Tag::from([("name".into(), Value::String("player".into()))])),
        ),
        ("mannequin", "pose", Value::String("invalid".into())),
        ("furnace_minecart", "PushX", Value::Double(10.01)),
        ("furnace_minecart", "PushZ", Value::Double(f64::NAN)),
        ("furnace_minecart", "Fuel", Value::Short(32001)),
        ("furnace_minecart", "Fuel", Value::Short(-1)),
        ("zombie_horse", "Owner", Value::String("player".into())),
        ("cushion", "color", Value::String("sky_blue".into())),
    ] {
        let mut member = entity(&format!("minecraft:{kind}"));
        member.insert(key.into(), value);
        let board = data(&group(entity("minecraft:minecart"), member));
        assert!(board.entities_for_paste(false).unwrap().rows.is_empty());
        assert!(board.entities_for_paste(true).is_err(), "{kind} {key}");
    }
}

mod boxes {
    use super::*;
    fn slot(slot: i32, id: &str, count: i32) -> Value {
        Value::Compound(Tag::from([
            ("slot".into(), Value::Int(slot)),
            (
                "item".into(),
                Value::Compound(Tag::from([
                    ("id".into(), Value::String(id.into())),
                    ("count".into(), Value::Int(count)),
                ])),
            ),
        ]))
    }
    fn holder(entity_id: &str, id: &str, rows: Vec<Value>) -> Tag {
        let mut root = entity(entity_id);
        let item = Value::Compound(Tag::from([
            ("id".into(), Value::String(id.into())),
            (
                "components".into(),
                Value::Compound(Tag::from([(
                    "minecraft:container".into(),
                    Value::List(rows),
                )])),
            ),
        ]));
        root.insert(
            if entity_id == "minecraft:item_display" {
                "item"
            } else {
                "Item"
            }
            .into(),
            item,
        );
        root
    }
    const RED: &str = "minecraft:red_shulker_box";
    const STONE: &str = "minecraft:stone";

    #[test]
    fn sparse_items_survive_and_use_one_maximum_per_id_across_groups() {
        for id in [
            "minecraft:item",
            "minecraft:item_frame",
            "minecraft:glow_item_frame",
            "minecraft:item_display",
        ] {
            let mut original = holder(
                id,
                RED,
                vec![slot(0, STONE, 32), slot(26, "minecraft:dirt", 64)],
            );
            let mut board = data(&original);
            board.stored.extend(
                data(&holder(
                    id,
                    RED,
                    vec![slot(4, STONE, 63), slot(3, STONE, 1)],
                ))
                .stored,
            );
            let raw = board.stored[0].raw().2.to_vec();
            let plan = board.entities_for_paste(true).unwrap();
            assert_eq!(
                plan.registry,
                format!("d{id}\ns64minecraft:dirt\ni{RED}\ns63{STONE}")
            );
            original.remove("UUIDMost");
            original.remove("UUID");
            assert_eq!(
                fastnbt::from_bytes::<Tag>(&plan.rows[0].tag).unwrap(),
                original
            );
            assert_eq!(board.stored[0].raw().2, raw);
        }
    }

    #[test]
    fn all_slots_and_singleton_alternative_are_registered() {
        let mut rows: Vec<_> = (0..27).map(|i| slot(i, STONE, 1)).collect();
        let Value::Compound(first) = &mut rows[0] else {
            panic!()
        };
        first.insert("item".into(), Value::String("minecraft:unspecified".into()));
        let board = data(&holder("minecraft:item", "minecraft:shulker_box", rows));
        let registry = board.entities_for_paste(true).unwrap().registry;
        assert!(registry.contains("s01minecraft:unspecified"));
        assert!(registry.contains("s01minecraft:stone"));
    }

    #[test]
    fn invalid_slots_and_nested_payloads_refuse_the_entire_edit() {
        let mut component = slot(0, STONE, 1);
        let Value::Compound(row) = &mut component else {
            panic!()
        };
        let Some(Value::Compound(item)) = row.get_mut("item") else {
            panic!()
        };
        item.insert(
            "components".into(),
            Value::Compound(Tag::from([("minecraft:entity_data".into(), Value::Int(1))])),
        );
        for rows in [
            vec![component],
            vec![slot(0, STONE, 0)],
            vec![slot(0, STONE, 100)],
            vec![slot(0, STONE, 1), slot(0, STONE, 1)],
            vec![slot(0, STONE, 1); 28],
            vec![slot(27, STONE, 1)],
            vec![slot(-1, STONE, 1)],
            vec![slot(0, RED, 1)],
            vec![slot(0, "mod:stone", 1)],
            vec![Value::Int(0)],
            vec![Value::Compound(Tag::new())],
        ] {
            let mut board = data(&entity("minecraft:marker"));
            board
                .stored
                .extend(data(&holder("minecraft:item", RED, rows)).stored);
            assert!(board.entities_for_paste(true).is_err());
            assert!(board.entities_for_paste(false).unwrap().rows.is_empty());
        }
    }
    #[test]
    fn only_allow_container_on_an_exact_unmodified_box() {
        for id in ["minecraft:stone", "minecraft:unregistered_shulker_box"] {
            assert!(
                data(&holder("minecraft:item", id, vec![slot(0, STONE, 3)]))
                    .entities_for_paste(true)
                    .is_err()
            );
        }
        let mut original = holder("minecraft:item", RED, vec![slot(0, STONE, 3)]);
        let Some(Value::Compound(stack)) = original.get_mut("Item") else {
            panic!()
        };
        stack.insert("count".into(), Value::Int(2));
        assert!(data(&original).entities_for_paste(true).is_err());
        let Some(Value::Compound(stack)) = original.get_mut("Item") else {
            panic!()
        };
        stack.remove("count");
        let Some(Value::Compound(components)) = stack.get_mut("components") else {
            panic!()
        };
        components.insert("minecraft:custom_data".into(), Value::Compound(Tag::new()));
        assert!(data(&original).entities_for_paste(true).is_err());
    }
}
