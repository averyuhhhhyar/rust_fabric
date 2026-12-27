// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use fastnbt::{ByteArray, nbt};

struct Text;
impl Services for Text {
    fn component(&mut self, text: &str) -> Result<String> {
        Ok(format!("rewritten:{text}"))
    }
    fn profession(&mut self) -> Result<i32> {
        Ok(4)
    }
}

fn fix(kind: Kind, value: Value, source: i32, target: i32) -> Result<Value> {
    let bytes = fastnbt::to_bytes(&value).unwrap();
    let fixed = migrate(kind as i32, source, target, &bytes, &mut Text)?;
    Ok(fastnbt::from_bytes_with_opts(&fixed, fastnbt::DeOpts::new()).unwrap())
}

#[test]
fn old_beds_only_append_to_the_existing_list() {
    let blocks = Value::ByteArray(ByteArray::new(vec![0, 26]));
    let chunk = nbt!({"Level":{"xPos":-2,"zPos":11,"Sections":[{"Y":-2i8,"Blocks":blocks.clone()}],"TileEntities":[]}});
    let expected = nbt!({"Level":{"xPos":-2,"zPos":11,"Sections":[{"Y":-2i8,"Blocks":blocks.clone()}],"TileEntities":[{"id":"bed","x":-31,"y":-32,"z":176}]}});
    assert_eq!(
        fix(Kind::Chunk, chunk.clone(), 1124, 1343).unwrap(),
        expected
    );
    assert_eq!(fix(Kind::Chunk, chunk.clone(), 1125, 1343).unwrap(), chunk);
    let missing = nbt!({"Level":{"Sections":[{"Blocks":blocks}]}});
    assert_eq!(
        fix(Kind::Chunk, missing.clone(), -1, 1343).unwrap(),
        missing
    );
}

#[test]
fn inventories_inside_chunks_do_not_touch_opaque_keys() {
    let input = nbt!({"Level":{
        "Entities":[{"id":"Zombie","Equipment":[{"id":1i16}]}],
        "TileEntities":[{"id":"Chest","Items":[{"id":373i16,"Damage":16385i16}]},{"id":"other:machine","Items":[{"id":1i16}]}]
    }});
    let expected = nbt!({"Level":{
        "Entities":[{"id":"minecraft:zombie","HandItems":[{"id":"minecraft:stone"},{}]}],
        "TileEntities":[{"id":"minecraft:chest","Items":[{"id":"minecraft:splash_potion","Damage":0i16,"tag":{"Potion":"minecraft:regeneration"}}]},{"id":"other:machine","Items":[{"id":1i16}]}]
    }});
    assert_eq!(fix(Kind::Chunk, input, -1, 1343).unwrap(), expected);
}

#[test]
fn passengers_and_villager_trades() {
    let input = nbt!({"id":"Pig","Riding":{"id":"Villager","Offers":{"Recipes":[{"buy":{"id":1i16},"sell":{"id":355i16}}]}}});
    let expected = nbt!({"id":"minecraft:villager","Passengers":[{"id":"minecraft:pig"}],"Offers":{"Recipes":[{"buy":{"id":"minecraft:stone"},"sell":{"id":"minecraft:bed","Damage":14i16}}]}});
    assert_eq!(fix(Kind::Entity, input, -1, 1343).unwrap(), expected);
}

#[test]
fn nested_spawner_entity_and_drop_chances() {
    let input = nbt!({"id":"MobSpawner","EntityId":"Pig","SpawnPotentials":[{"Type":"Skeleton","Properties":{"SkeletonType":1i8,"DropChances":[0.0f32]}}]});
    let expected = nbt!({"id":"minecraft:mob_spawner","SpawnData":{"id":"minecraft:pig"},"SpawnPotentials":[{"Entity":{"id":"minecraft:wither_skeleton"}}]});
    assert_eq!(fix(Kind::Tile, input, 0, 1343).unwrap(), expected);
    assert_eq!(
        fix(Kind::Tile, nbt!({"id":"MobSpawner"}), 0, 1343),
        Err(Fault::Missing)
    );
}

#[test]
fn version_edges_and_text() {
    let sign = nbt!({"id":"Sign","Text1":"raw"});
    assert_eq!(
        fix(Kind::Tile, sign.clone(), 100, 1343).unwrap(),
        nbt!({"id":"minecraft:sign","Text1":"rewritten:raw","Text2":"rewritten:","Text3":"rewritten:","Text4":"rewritten:"})
    );
    assert_eq!(
        fix(Kind::Tile, sign, 101, 1343).unwrap(),
        nbt!({"id":"minecraft:sign","Text1":"raw"})
    );
    assert_eq!(
        fix(Kind::Entity, nbt!({"id":"Pig"}), 704, 1343),
        Err(Fault::Identifier("Pig".into()))
    );
    assert_eq!(
        fix(
            Kind::Entity,
            nbt!({"id":"Zombie","IsVillager":1i8}),
            0,
            1343
        )
        .unwrap(),
        nbt!({"id":"minecraft:zombie_villager","Profession":3})
    );
    assert_eq!(
        fix(Kind::Options, nbt!({"lang":"FR"}), 0, 505).unwrap(),
        nbt!({"lang":"FR","useVbo":"true"})
    );
}

#[test]
fn item_overrides_and_nested_block_items() {
    let item = nbt!({"id":"minecraft:banner","tag":{"BlockEntityTag":{"Base":23i16}}});
    assert_eq!(
        fix(Kind::Item, item, 0, 1343).unwrap(),
        nbt!({"id":"minecraft:banner","Damage":7i16})
    );
    let nested = nbt!({"id":"minecraft:chest","tag":{"BlockEntityTag":{"Items":[{"id":1i16}]}}});
    let expected = nbt!({"id":"minecraft:chest","tag":{"BlockEntityTag":{"Items":[{"id":"minecraft:stone"}]}}});
    assert_eq!(fix(Kind::Item, nested, 0, 1343).unwrap(), expected);
    assert_eq!(
        fix(Kind::Item, nbt!({"id":0i16}), 0, 1343).unwrap(),
        nbt!({"id":0i16})
    );
}

#[test]
fn malformed_and_oversized_inputs_are_not_converted() {
    for bytes in [
        vec![],
        vec![10, 0, 0, 0, 11],
        vec![10, 0, 0, 7, 0, 0, 127, 255, 255, 255],
        vec![0; LIMIT + 1],
    ] {
        assert_eq!(migrate(1, 0, 1343, &bytes, &mut Text), Err(Fault::Invalid));
    }
    let root = fastnbt::to_bytes(&nbt!({"x":1})).unwrap();
    for (kind, source, target) in [(-1, 0, 1300), (8, 0, 1300), (1, 1500, 1510), (0, 10, 10)] {
        assert_eq!(
            migrate(kind, source, target, &root, &mut Text),
            Err(Fault::Invalid)
        );
    }
}

#[test]
fn bound_legacy_codec_calls_and_their_live_text() {
    let mut migration = Migration {
        source: 0,
        target: 1343,
        remaining: 2,
        text_remaining: "rewritten:x".len(),
        services: &mut Text,
    };
    assert_eq!(migration.component("x").unwrap(), "rewritten:x");
    assert_eq!(migration.component("y"), Err(Fault::Invalid));
    migration.text_remaining = LIMIT;
    assert_eq!(migration.component(""), Err(Fault::Invalid));
}
