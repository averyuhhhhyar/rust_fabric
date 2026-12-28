use super::*;

#[test]
fn data_index_selects_exact_packaged_server_bytes_only() -> Result<()> {
    let mut assets = Assets::default();
    assets.add_json("assets/amber/models/block/slate.json".into(), json!({}))?;
    assert!(assets.data_index().is_err());
    let tag = "data/minecraft/tags/block/mineable/pickaxe.json";
    let recipe = "data/amber/recipe/wall.json";
    assets
        .mining
        .insert(tag.into(), BTreeSet::from(["amber:slate".into()]));
    assets.add_json(
        recipe.into(),
        json!({"type":"minecraft:crafting_shapeless"}),
    )?;
    let mut files = BTreeMap::new();
    assets.package(&mut files)?;
    let hash = |path: &str| crate::tools::digest(&files[path]);
    let expected = format!("{} {recipe}\n{} {tag}\n", hash(recipe), hash(tag));
    assert_eq!(assets.data_index()?, expected.as_bytes());
    Ok(())
}

#[test]
fn builtin_pack_index_is_sorted_selected_and_verified() -> Result<()> {
    let first = record("builtin_pack", "amber:extra", &[("activation", "NORMAL")]);
    let second = record(
        "builtin_pack",
        "amber:base",
        &[("activation", "ALWAYS_ENABLED")],
    );
    let selected = |key: &str| key == "content.builtin_packs";
    let mut assets = Assets::default();
    assert!(assets.scan(&first, "amber", data_only).is_err());
    assert!(assets.scan(&first, "other", selected).is_err());
    assets.scan(&first, "amber", selected)?;
    assets.scan(&second, "amber", selected)?;
    assets.scan(&first, "amber", selected)?;
    let mut files = BTreeMap::new();
    for pack in ["base", "extra"] {
        files.insert(
            format!("resourcepacks/{pack}/data/amber/foo.txt"),
            Cow::Owned(vec![1]),
        );
    }
    assets.package(&mut files)?;
    assert_eq!(&*files[PACK_INDEX], b"base ALWAYS_ENABLED\nextra NORMAL\n");
    assets.verify(|name| Ok(files[name].to_vec()))?;
    files.insert(PACK_INDEX.to_owned(), Cow::Owned(vec![]));
    assert!(assets.verify(|name| Ok(files[name].to_vec())).is_err());
    Ok(())
}

fn record(kind: &str, id: &str, fields: &[(&str, &str)]) -> Vec<u8> {
    let bytes = serde_json::to_vec(&(kind, id, fields)).unwrap();
    [PREFIX, BASE64_NOPAD.encode(&bytes).as_bytes(), b"]__"].concat()
}

fn item(fields: &[(&str, &str)]) -> Vec<u8> {
    record("item", "amber:gem", fields)
}

#[test]
fn deterministic_models_and_translations_preserve_custom_assets() -> Result<()> {
    let gem = item(&[
        ("texture", "minecraft:item/amethyst_shard"),
        ("fr_fr", "Gemme"),
        ("en_us", "Gem"),
    ]);
    let pet = record(
        "entity",
        "amber:pets/fox",
        &[("fr_fr", "Renard"), ("en_us", "Fox")],
    );
    let author = "assets/amber/items/custom.json";
    let lang = "assets/amber/lang/en_us.json";
    let base = BTreeMap::from([
        (
            lang.to_owned(),
            Cow::Borrowed(br#"{"custom":"Author"}"#.as_slice()),
        ),
        (author.to_owned(), Cow::Borrowed(b"custom".as_slice())),
    ]);
    let mut merged = base.clone();
    let mut assets = Assets::default();
    assets.scan(
        &[b"unrelated_".as_slice(), &pet, &gem, &gem].concat(),
        "amber",
        |_| true,
    )?;
    assert_eq!(assets.paths().len(), 4);
    assets.package(&mut merged)?;
    let mut reordered = Assets::default();
    reordered.scan(&gem, "amber", |key| key == "content.items")?;
    reordered.scan(&pet, "amber", |key| key == "content.mobs")?;
    let mut second = base.clone();
    reordered.package(&mut second)?;
    assert_eq!(merged, second);
    assert_eq!(merged[author], base[author]);
    let text = |path: &str| serde_json::from_slice::<serde_json::Value>(&merged[path]).unwrap();
    assert_eq!(
        text("assets/amber/items/gem.json"),
        json!({"model":{"type":"minecraft:model","model":"amber:item/gem"}})
    );
    assert_eq!(
        text("assets/amber/models/item/gem.json"),
        json!({"parent":"minecraft:item/generated","textures":{"layer0":"minecraft:item/amethyst_shard"}})
    );
    assert_eq!(
        text(lang),
        json!({"custom":"Author","item.amber.gem":"Gem","entity.amber.pets.fox":"Fox"})
    );
    assert_eq!(
        text("assets/amber/lang/fr_fr.json")["entity.amber.pets.fox"],
        "Renard"
    );
    assets.verify(|path| Ok(merged[path].to_vec()))?;
    merged.insert(lang.into(), Cow::Borrowed(b"{}"));
    assert!(assets.verify(|path| Ok(merged[path].to_vec())).is_err());
    Ok(())
}

#[test]
fn reference_and_handheld_model_choices() -> Result<()> {
    let mut assets = Assets::default();
    assets.scan(
        &item(&[("model", "minecraft:item/diamond")]),
        "amber",
        |key| key == "content.items",
    )?;
    assets.scan(
        &record("item", "amber:tool", &[("handheld", "amber:item/axe")]),
        "amber",
        |key| key == "content.items",
    )?;
    assert_eq!(assets.generated.len(), 3);
    let model =
        |path: &str| serde_json::from_slice::<serde_json::Value>(&assets.generated[path]).unwrap();
    assert_eq!(
        model("assets/amber/items/gem.json")["model"]["model"],
        "minecraft:item/diamond"
    );
    assert_eq!(
        model("assets/amber/models/item/tool.json")["parent"],
        "minecraft:item/handheld"
    );
    Ok(())
}

#[test]
fn reject_invalid_records() {
    for id in [
        "missing",
        "other:foreign",
        "amber:",
        "amber:/abs",
        "amber:a//b",
        "amber:..",
        "amber:../path",
        "amber:UPPER",
        "amber:bad\\key",
    ] {
        let bad = record("item", id, &[("en_us", "Name")]);
        assert!(
            Assets::default().scan(&bad, "amber", |_| true).is_err(),
            "{id}"
        );
    }
    for bad in [
        PREFIX.to_vec(),
        [PREFIX, b"!]__"].concat(),
        [PREFIX, &vec![b'a'; 65537], b"]__"].concat(),
        item(&[]),
        item(&[("texture", "minecraft:a"), ("model", "amber:b")]),
        item(&[("texture", "minecraft:../x")]),
        item(&[("handheld", "amber:file.png")]),
        item(&[("bad_key!", "Text")]),
        item(&[("fr_fr", " ")]),
        item(&[("en_us", "X"), ("en_us", "Y")]),
        record("entity", "amber:pet", &[("model", "minecraft:item/stick")]),
        record("invalid", "amber:a", &[("en_us", "A")]),
        [item(&[("en_us", "A")]), item(&[("en_us", "B")])].concat(),
        [
            record("item", "amber:x/a", &[("en_us", "A")]),
            record("item", "amber:x.a", &[("en_us", "B")]),
        ]
        .concat(),
    ] {
        assert!(Assets::default().scan(&bad, "amber", |_| true).is_err());
    }
    assert!(
        Assets::default()
            .scan(&item(&[("en_us", "A")]), "amber", |key| key
                == "content.mobs")
            .is_err()
    );
}

#[test]
fn reject_overwriting_authored_assets() -> Result<()> {
    let mut assets = Assets::default();
    assets.scan(
        &item(&[("en_us", "Gem"), ("texture", "amber:item/gem")]),
        "amber",
        |key| key == "content.items",
    )?;
    for file in ["items/gem.json", "models/item/gem.json"] {
        let mut files = BTreeMap::from([(
            format!("assets/amber/{file}"),
            Cow::Borrowed(b"{}".as_slice()),
        )]);
        assert!(assets.package(&mut files).is_err());
    }
    for data in [
        r#"{"item.amber.gem":"other"}"#,
        r#"{"a":"a","a":"b"}"#,
        r#"{"a":0}"#,
        "[]",
        "{}{}",
    ] {
        let mut files = BTreeMap::from([(
            "assets/amber/lang/en_us.json".into(),
            Cow::Borrowed(data.as_bytes()),
        )]);
        assert!(assets.package(&mut files).is_err(), "{data}");
    }
    Ok(())
}

#[test]
fn generated_cube_has_blockstate_model_item_and_names() -> Result<()> {
    let mut assets = Assets::default();
    let cube = record(
        "block",
        "amber:lamp/bright",
        &[
            ("en_us", "Bright lamp"),
            ("fr_fr", "Lampe vive"),
            ("item", "true"),
            ("texture", "amber:block/bright"),
        ],
    );
    assets.scan(&cube, "amber", |key| {
        matches!(key, "content.blocks" | "content.block_item")
    })?;
    let mut files = BTreeMap::new();
    assets.package(&mut files)?;
    assert_eq!(files.len(), 5);
    let json = |path: &str| serde_json::from_slice::<serde_json::Value>(&files[path]).unwrap();
    assert_eq!(
        json("assets/amber/models/block/lamp/bright.json"),
        json!({"parent":"minecraft:block/cube_all","textures":{"all":"amber:block/bright"}})
    );
    assert_eq!(
        json("assets/amber/blockstates/lamp/bright.json"),
        json!({"variants":{"":{"model":"amber:block/lamp/bright"}}})
    );
    assert_eq!(
        json("assets/amber/items/lamp/bright.json"),
        json!({"model":{"type":"minecraft:model","model":"amber:block/lamp/bright"}})
    );
    assert_eq!(
        json("assets/amber/lang/fr_fr.json"),
        json!({"block.amber.lamp.bright":"Lampe vive"})
    );
    assets.verify(|path| Ok(files[path].to_vec()))?;
    assert!(
        Assets::default()
            .scan(&cube, "amber", |key| key == "content.blocks")
            .is_err()
    );
    Ok(())
}

#[test]
fn block_model_reference_does_not_imply_an_item() -> Result<()> {
    let cube = record(
        "block",
        "amber:plain",
        &[("model", "minecraft:block/stone")],
    );
    let mut assets = Assets::default();
    assets.scan(&cube, "amber", |key| key == "content.blocks")?;
    let state = "assets/amber/blockstates/plain.json";
    assert_eq!(assets.paths(), [state]);
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&assets.generated[state])?,
        json!({"variants":{"":{"model":"minecraft:block/stone"}}})
    );
    let mut authored = BTreeMap::from([(state.into(), Cow::Borrowed(b"{}".as_slice()))]);
    assert!(assets.package(&mut authored).is_err());
    assert!(
        Assets::default()
            .scan(&cube, "amber", |key| key == "content.items")
            .is_err()
    );
    Ok(())
}

#[test]
fn reject_duplicate_block_item_assets() {
    let gem = item(&[("texture", "amber:item/gem")]);
    let cube = record(
        "block",
        "amber:gem",
        &[("item", "true"), ("texture", "amber:block/gem")],
    );
    for bad in [
        [&gem[..], &cube[..]].concat(),
        [&cube[..], &gem[..]].concat(),
        record("block", "amber:gem", &[("item", "true"), ("en_us", "Gem")]),
        record("block", "amber:gem", &[("handheld", "amber:item/gem")]),
        record(
            "block",
            "amber:gem",
            &[("texture", "amber:block/gem"), ("item", "yes")],
        ),
        record(
            "block",
            "amber:gem",
            &[
                ("texture", "amber:block/gem"),
                ("item", "false"),
                ("item", "true"),
            ],
        ),
    ] {
        assert!(Assets::default().scan(&bad, "amber", |_| true).is_err());
    }
}

fn data_only(key: &str) -> bool {
    key == "content.data"
}

#[test]
fn flat_dimension_is_data_only_and_rejects_invalid_records() -> Result<()> {
    let table = r#"[[1,"minecraft:bedrock"],[383,"amber:brick"]]"#;
    let declare = |id: &str, fields: &[(&str, &str)]| record("flat_dimension", id, fields);
    let fields = [("biome", "minecraft:plains"), ("layers", table)];
    let data = declare("amber:quarry/deep", &fields);
    let mut assets = Assets::default();
    assert!(assets.scan(&data, "amber", |_| false).is_err());
    assert!(assets.scan(&data, "other", data_only).is_err());
    assets.scan(&data, "amber", data_only)?;
    assets.scan(&data, "amber", data_only)?;
    assert_eq!(assets.generated.len(), 1);
    let json: serde_json::Value =
        serde_json::from_slice(&assets.generated["data/amber/dimension/quarry/deep.json"])?;
    assert_eq!(
        json,
        serde_json::json!({
            "type":"minecraft:overworld",
            "generator":{"type":"minecraft:flat", "settings":{
                "biome":"minecraft:plains",
                "features":false,"lakes":false,"structure_overrides":[],
                "layers":[{"height":1,"block":"minecraft:bedrock"},{"height":383,"block":"amber:brick"}],
            }}
        })
    );
    for (biome, layers) in [
        ("a:b", "[]"),
        ("a:b", r#"[[0,"a:c"]]"#),
        ("a:b", r#"[[384,"a:c"],[1,"a:d"]]"#),
        ("a:b", r#"[[1,"a:../b"]]"#),
        ("a:b", r#"[[1,"a:b",2]]"#),
        ("#a:b", table),
        ("minecraft:../plains", table),
    ] {
        let bytes = declare("amber:bad", &[("biome", biome), ("layers", layers)]);
        assert!(Assets::default().scan(&bytes, "amber", data_only).is_err());
    }
    let mut different = fields.to_vec();
    different.push(("features", "true"));
    let conflict = declare("amber:quarry/deep", &different);
    assert!(assets.scan(&conflict, "amber", data_only).is_err());
    Ok(())
}

#[test]
fn ore_generation_emits_two_data_files_and_optional_biome_binding() -> Result<()> {
    let fields = [
        ("block", "amber:gem_ore"),
        ("replaces", "#minecraft:stone_ore_replaceables"),
        ("size", "8"),
        ("attempts", "3"),
        ("height", "-8..=24"),
        ("discard_air", "0.5"),
    ];
    let bytes = record("ore", "amber:vein", &fields);
    let mut assets = Assets::default();
    assert!(assets.scan(&bytes, "amber", |_| false).is_err());
    assets.scan(&bytes, "amber", data_only)?;
    assert_eq!(assets.generated.len(), 2);
    let read = |path: &str| -> Result<serde_json::Value> {
        Ok(serde_json::from_slice(&assets.generated[path])?)
    };
    let feature = read("data/amber/worldgen/feature/vein.json")?;
    assert_eq!(feature["type"], "minecraft:ore");
    assert_eq!(feature["targets"][0]["state"], "amber:gem_ore");
    assert_eq!(
        feature["targets"][0]["target"]["tag"],
        "minecraft:stone_ore_replaceables"
    );
    assert_eq!(feature["discard_chance_on_air_exposure"], 0.5);
    let placed = read("data/amber/worldgen/placed_feature/vein.json")?;
    assert_eq!(placed["feature"], "amber:vein");
    assert_eq!(placed["placement"][0]["count"], 3);
    assert_eq!(
        placed["placement"][2]["height"]["min_inclusive"]["absolute"],
        -8
    );
    assert_eq!(
        placed["placement"][2]["height"]["max_inclusive"]["absolute"],
        24
    );
    assert_eq!(placed["placement"][3]["type"], "minecraft:biome");
    for (index, bad) in [
        (0, "bad"),
        (1, "#a:../stone"),
        (2, "65"),
        (3, "0"),
        (3, "4097"),
        (4, "22..=2"),
        (4, "-2033..=0"),
        (4, "0..=2032"),
        (5, "NaN"),
        (5, "1.2"),
    ] {
        let mut invalid = fields;
        invalid[index].1 = bad;
        assert!(
            Assets::default()
                .scan(&record("ore", "amber:bad", &invalid), "amber", data_only)
                .is_err(),
            "{invalid:?}"
        );
    }
    Ok(())
}

#[test]
fn selected_data_files_use_vanilla_recipe_and_tag_formats() -> Result<()> {
    let tool = record(
        "recipe",
        "amber:craft/tool",
        &[
            ("result", "amber:tool"),
            ("pattern", r#"["XX"," S"]"#),
            ("key", r##"[["X","#amber:gems"],["S","minecraft:stick"]]"##),
            ("unlock", "#amber:gems"),
        ],
    );
    let values = [("values", r##"["amber:gem","#minecraft:planks"]"##)];
    let tag = record("item_tag", "amber:gems", &values);
    let bundle = [
        tag.clone(),
        record("block_tag", "amber:gems", &values),
        tool.clone(),
        record(
            "recipe",
            "amber:press",
            &[
                ("result", "amber:gem"),
                ("count", "3"),
                ("ingredients", r#"["amber:raw","amber:raw"]"#),
            ],
        ),
        record(
            "recipe",
            "amber:smelt",
            &[
                ("result", "amber:gem"),
                ("smelting", "amber:raw"),
                ("experience", "0.5"),
            ],
        ),
        record(
            "recipe",
            "amber:cut",
            &[("result", "amber:gem"), ("stonecutting", "amber:stone")],
        ),
    ]
    .concat();
    let mut data = Assets::default();
    data.scan(&bundle, "amber", data_only)?;
    data.scan(&tool, "amber", data_only)?;
    assert_eq!(data.paths().len(), 7);
    let mut files = BTreeMap::new();
    data.package(&mut files)?;
    data.verify(|path| Ok(files[path].to_vec()))?;
    let load = |p: &str| serde_json::from_slice::<serde_json::Value>(&files[p]).unwrap();
    let shaped = load("data/amber/recipe/craft/tool.json");
    assert_eq!(
        shaped,
        json!({"type":"minecraft:crafting_shaped","result":{"id":"amber:tool","count":1},"pattern":["XX"," S"],"key":{"X":"#amber:gems","S":"minecraft:stick"}})
    );
    let advancement = load("data/amber/advancement/recipes/misc/craft/tool.json");
    assert_eq!(
        advancement["rewards"]["recipes"],
        json!(["amber:craft/tool"])
    );
    assert_eq!(
        advancement["criteria"]["has_material"]["conditions"]["items"][0]["items"],
        "#amber:gems"
    );
    assert_eq!(
        load("data/amber/tags/item/gems.json"),
        json!({"values":["amber:gem","#minecraft:planks"]})
    );
    assert_eq!(
        load("data/amber/tags/block/gems.json"),
        load("data/amber/tags/item/gems.json")
    );
    let press = load("data/amber/recipe/press.json");
    assert_eq!(press["ingredients"], json!(["amber:raw", "amber:raw"]));
    assert_eq!(press["result"]["count"], 3);
    assert_eq!(
        load("data/amber/recipe/smelt.json"),
        json!({"type":"minecraft:smelting","ingredient":"amber:raw","experience":0.5,"cookingtime":200,"result":{"id":"amber:gem","count":1}})
    );
    assert_eq!(
        load("data/amber/recipe/cut.json")["type"],
        "minecraft:stonecutting"
    );
    assert!(
        Assets::default()
            .scan(&tag, "amber", |k| k == "content.items")
            .is_err()
    );
    assert!(data.package(&mut files).is_err());
    files.insert("data/amber/recipe/press.json".into(), Cow::Borrowed(b"{}"));
    assert!(data.verify(|path| Ok(files[path].to_vec())).is_err());
    Ok(())
}

#[test]
fn reject_invalid_data_before_packaging() {
    let invalid = |record: Vec<u8>| {
        assert!(Assets::default().scan(&record, "amber", data_only).is_err());
    };
    let shaped = |pattern, key| {
        record(
            "recipe",
            "amber:tool",
            &[("result", "amber:gem"), ("pattern", pattern), ("key", key)],
        )
    };
    let x = r#"[["X","amber:gem"]]"#;
    for pattern in [
        r#"[]"#,
        r#"["XXXX"]"#,
        r#"["X","X","X","X"]"#,
        r#"["XX","X"]"#,
        r#"[" X"]"#,
        r#"["   "]"#,
        r#"["Y"]"#,
        r#"["é"]"#,
    ] {
        invalid(shaped(pattern, x));
    }
    for key in [
        r#"[]"#,
        r#"[["X","amber:gem"],["Y","amber:raw"]]"#,
        r#"[["X","amber:gem"],["X","amber:gem"]]"#,
        r#"[[" ","amber:gem"]]"#,
    ] {
        invalid(shaped(r#"["X"]"#, key));
    }
    for list in [
        r#"[]"#,
        r#"["amber:gem","amber:gem"]"#,
        r##"["#amber:tag"]"##,
        r#"["raw"]"#,
        r#"["amber:../raw"]"#,
    ] {
        invalid(record("item_tag", "amber:tag", &[("values", list)]));
    }
    let overlong = serde_json::to_string(&vec!["amber:gem"; 10]).unwrap();
    invalid(record(
        "recipe",
        "amber:r",
        &[("result", "amber:q"), ("ingredients", &overlong)],
    ));
    for extra in [
        ("count", "0"),
        ("count", "100"),
        ("unlock", "#unqualified"),
        ("result", "amber:duplicate"),
        ("unknown", "value"),
        ("stonecutting", "amber:q"),
        ("experience", "inf"),
        ("experience", "NaN"),
        ("experience", "-1"),
        ("cooking_time", "0"),
    ] {
        invalid(record(
            "recipe",
            "amber:r",
            &[("result", "amber:gem"), ("smelting", "amber:raw"), extra],
        ));
    }
    for result in ["#amber:gems", "bad", "minecraft:air"] {
        invalid(record(
            "recipe",
            "amber:r",
            &[("result", result), ("smelting", "amber:raw")],
        ));
    }
    let cut = [("result", "amber:gem"), ("stonecutting", "amber:raw")];
    for id in ["other:r", "amber:../raw", "amber:raw.json"] {
        invalid(record("recipe", id, &cut));
    }
    invalid([record("recipe", "amber:tool", &cut), shaped(r#"["X"]"#, x)].concat());
}

#[test]
fn block_loot_is_selected_with_the_block() -> Result<()> {
    let path = "data/amber/loot_table/blocks/ore/raw.json";
    let recipe = |fields: &[(&str, &str)]| record("block", "amber:ore/raw", fields);
    let mut data = Assets::default();
    let this = recipe(&[("drop", "self")]);
    data.scan(&this, "amber", |k| {
        matches!(k, "content.blocks" | "content.block_item")
    })?;
    assert_eq!(data.paths(), [path]);
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&data.generated[path])?,
        json!({
            "type":"minecraft:block", "random_sequence":"amber:blocks/ore/raw",
            "pools":[{"rolls":1,"condition":{"type":"minecraft:survives_explosion"},
                      "entries":[{"type":"minecraft:item","name":"amber:ore/raw"}]}]
        })
    );
    let mut existing = BTreeMap::from([(path.to_owned(), Cow::Borrowed(b"{}".as_slice()))]);
    assert!(data.package(&mut existing).is_err());
    let gem = recipe(&[
        ("drop", "amber:gem"),
        ("drop_count", "2"),
        ("silk_touch", "true"),
    ]);
    assert!(data.scan(&gem, "amber", |_| true).is_err());
    let mut custom = Assets::default();
    custom.scan(&gem, "amber", |_| true)?;
    let table: serde_json::Value = serde_json::from_slice(&custom.generated[path])?;
    let choices = &table["pools"][0]["entries"][0]["children"];
    assert_eq!(choices[0]["condition"], "minecraft:tool/can_silk_touch");
    assert_eq!(choices[0]["name"], "amber:ore/raw");
    assert_eq!(choices[1]["name"], "amber:gem");
    assert_eq!(
        choices[1]["modifier"],
        json!([{"type":"minecraft:set_count","count":2},{"type":"minecraft:explosion_decay"}])
    );
    assert!(table["pools"][0].get("condition").is_none());
    for bad in [
        this,
        gem,
        recipe(&[("drop", "amber:ore/raw")]),
        recipe(&[("drop", "minecraft:air")]),
        recipe(&[("drop", "#minecraft:stone")]),
        recipe(&[("drop", "amber:gem"), ("drop", "amber:gem")]),
        recipe(&[("drop_count", "2")]),
        recipe(&[("drop", "amber:gem"), ("drop_count", "0")]),
        recipe(&[("drop", "amber:gem"), ("drop_count", "100")]),
        recipe(&[("drop", "amber:gem"), ("silk_touch", "1")]),
    ] {
        assert!(
            Assets::default()
                .scan(&bad, "amber", |k| k == "content.blocks")
                .is_err()
        );
    }
    Assets::default().scan(&recipe(&[("drop", "minecraft:stone")]), "amber", |k| {
        k == "content.blocks"
    })?;
    Ok(())
}

#[test]
fn mining_tags_are_scoped_sorted_and_additive() -> Result<()> {
    let tool = "data/minecraft/tags/block/mineable/pickaxe.json";
    let tier = "data/minecraft/tags/block/needs_iron_tool.json";
    let tag = |id, s| record("block", id, &[("mineable", s)]);
    let selected = |k: &str| k == "content.blocks";
    let a = tag("amber:zinc", "pickaxe:iron");
    let b = tag("amber:agate", "pickaxe");
    let mut data = Assets::default();
    for bytes in [&a, &b, &a] {
        data.scan(bytes, "amber", selected)?;
    }
    assert_eq!(data.paths(), [tool, tier]);
    let mut files = BTreeMap::new();
    data.package(&mut files)?;
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&files[tool])?,
        json!({"values":["amber:agate","amber:zinc"]})
    );
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&files[tier])?,
        json!({"values":["amber:zinc"]})
    );
    data.verify(|p| Ok(files[p].to_vec()))?;
    files.insert(tier.to_owned(), Cow::Borrowed(b"{}".as_slice()));
    assert!(data.verify(|p| Ok(files[p].to_vec())).is_err());
    files.remove(tool);
    assert!(data.package(&mut files).is_err());
    for invalid in [
        "",
        "sword",
        "../pickaxe",
        "pickaxe:copper",
        "axe:",
        "hoe:../iron",
        "pickaxe:iron:stone",
    ] {
        assert!(
            Assets::default()
                .scan(&tag("amber:raw", invalid), "amber", selected)
                .is_err()
        );
    }
    assert!(
        Assets::default()
            .scan(&tag("other:raw", "hoe"), "amber", selected)
            .is_err()
    );
    assert!(Assets::default().scan(&a, "amber", |_| false).is_err());
    Ok(())
}

#[test]
fn advancements_and_conditions_are_data_only() -> Result<()> {
    let entries = json!([
        ["a", ["HasItem", "#amber:gem"]],
        ["b", ["Consumes", "minecraft:apple"]],
        ["c", ["Places", "amber:block"]],
        ["d", ["EntersDimension", "minecraft:the_nether"]],
        ["e", ["Kills", "minecraft:blaze"]],
        ["f", ["Unlocks", "amber:press"]],
        ["g", ["Tick", null]],
        ["h", ["Impossible", null]]
    ])
    .to_string();
    let adv = record(
        "advancement",
        "amber:collector",
        &[
            ("criteria", &entries),
            (
                "requirements",
                r#"[["a","b"],["c","d"],["e","f"],["g","h"]]"#,
            ),
            ("icon", "amber:gem"),
            ("title", "Found"),
            ("title_key", "amber.found"),
            ("description", "A gem"),
            ("frame", "challenge"),
            ("toast", "false"),
            ("hidden", "true"),
            ("recipes", r#"["amber:press"]"#),
            ("experience", "4"),
            ("when", r#"["NoMods",["other"]]"#),
        ],
    );
    let recipe = record(
        "recipe",
        "amber:press",
        &[
            ("ingredients", r#"["minecraft:stick"]"#),
            ("result", "amber:gem"),
            ("unlock", "minecraft:stick"),
            ("when", r#"["AllMods",["amber"]]"#),
        ],
    );
    let mut assets = Assets::default();
    assert!(assets.scan(&adv, "amber", |_| false).is_err());
    assert!(assets.scan(&adv, "other", |_| true).is_err());
    assets.scan(&[adv.clone(), recipe, adv].concat(), "amber", |key| {
        key == "content.data"
    })?;
    let mut files = BTreeMap::new();
    assets.package(&mut files)?;
    assert_eq!(files.len(), 3);
    let read = |name: &str| {
        serde_json::from_slice::<serde_json::Value>(&files[&format!("data/amber/{name}.json")])
            .unwrap()
    };
    let a = read("advancement/collector");
    assert_eq!(
        a["criteria"]["a"]["conditions"]["items"][0]["items"],
        "#amber:gem"
    );
    assert_eq!(a["criteria"]["b"]["trigger"], "minecraft:consume_item");
    assert_eq!(
        a["criteria"]["c"]["conditions"]["location"]["blocks"],
        "amber:block"
    );
    assert_eq!(
        a["criteria"]["d"]["conditions"]["to"],
        "minecraft:the_nether"
    );
    assert_eq!(
        a["criteria"]["e"]["conditions"]["entity"]["predicate"]["minecraft:entity_type"],
        "minecraft:blaze"
    );
    assert_eq!(a["criteria"]["f"]["conditions"]["recipes"], "amber:press");
    assert_eq!(a["criteria"]["g"], json!({"trigger":"minecraft:tick"}));
    assert_eq!(
        a["criteria"]["h"],
        json!({"trigger":"minecraft:impossible"})
    );
    assert_eq!(
        a["display"]["title"],
        json!({"translate":"amber.found","fallback":"Found"})
    );
    assert_eq!(a["display"]["show_toast"], false);
    assert_eq!(
        a["rewards"],
        json!({"recipes":["amber:press"],"experience":4})
    );
    assert_eq!(
        a["fabric:load_conditions"],
        json!([{"condition":"fabric:not","value":{"condition":"fabric:any_mods_loaded","values":["other"]}}])
    );
    for path in ["advancement/recipes/misc/press", "recipe/press"] {
        assert_eq!(
            read(path)["fabric:load_conditions"],
            json!([{"condition":"fabric:all_mods_loaded","values":["amber"]}])
        );
    }
    let collision = record(
        "advancement",
        "amber:recipes/misc/press",
        &[("criteria", &entries)],
    );
    assert!(assets.scan(&collision, "amber", |_| true).is_err());
    assets.verify(|path| Ok(files[path].to_vec()))
}

#[test]
fn reject_untrusted_advancement_records() {
    let criteria = r#"[["a",["Tick",null]],["b",["Impossible",null]]]"#;
    for (key, value) in [
        ("criteria", r#"[["a",["HasItem",null]]]"#),
        ("criteria", "[]"),
        ("criteria", r#"[["a",["Tick","m:x"]]]"#),
        ("criteria", r#"[["a",["Kills","a:../b"]]]"#),
        ("criteria", r#"[["a",["Tick",null]],["a",["Tick",null]]]"#),
        ("requirements", r#"[["a"],["unknown"]]"#),
        ("requirements", r#"[["b"]]"#),
        ("requirements", r#"[["a","a","b"]]"#),
        ("requirements", "[[]]"),
        ("parent", "amber:collector"),
        ("experience", "-1"),
        ("recipes", r#"["amber:x","amber:x"]"#),
        ("icon", "amber:gem"),
        ("hidden", "false"),
        ("title", "No icon"),
        ("when", r#"["AnyMods",[]]"#),
        ("when", r#"["AllMods",["BAD"]]"#),
        ("when", r#"["AnyMods",["amber","amber"]]"#),
        ("when", r#"["Unknown",["other"]]"#),
    ] {
        let mut fields = vec![(key, value)];
        if key != "criteria" {
            fields.push(("criteria", criteria));
        }
        let bytes = record("advancement", "amber:collector", &fields);
        assert!(
            Assets::default().scan(&bytes, "amber", |_| true).is_err(),
            "{key}: {value}"
        );
    }
}

#[test]
fn surface_decorations_select_host_and_clearance_without_replacing_terrain() -> Result<()> {
    for host in ["minecraft:grass_block", "#amber:soil"] {
        let bytes = record(
            "surface_scatter",
            "amber:flowers",
            &[
                ("block", "minecraft:dandelion"),
                ("on", host),
                ("attempts", "8"),
            ],
        );
        let mut assets = Assets::default();
        assets.scan(&bytes, "amber", data_only)?;
        let get = |kind: &str| -> Result<serde_json::Value> {
            Ok(serde_json::from_slice(
                &assets.generated[&format!("data/amber/worldgen/{kind}/flowers.json")],
            )?)
        };
        assert_eq!(
            get("feature")?,
            json!({"type":"minecraft:simple_block","to_place":{"id":"minecraft:dandelion"}})
        );
        let placement = &get("placed_feature")?["placement"];
        assert_eq!(placement[0]["count"], 8);
        assert_eq!(placement[2]["heightmap"], "WORLD_SURFACE_WG");
        let predicate = &placement[3]["predicate"];
        assert_eq!(predicate["type"], "minecraft:all_of");
        let checks = &predicate["predicates"];
        for i in 0..2 {
            assert_eq!(
                checks[i],
                json!({"type":"minecraft:matching_blocks","blocks":["minecraft:air"],"offset":[0,i,0]})
            );
        }
        assert_eq!(checks[2]["offset"], json!([0, -1, 0]));
        if let Some(tag) = host.strip_prefix('#') {
            assert_eq!(checks[2]["tag"], tag);
        } else {
            assert_eq!(checks[2]["blocks"], json!([host]));
        }
        assert_eq!(placement[4]["type"], "minecraft:biome");
    }
    for (host, attempts) in [
        ("a:b", "0"),
        ("a:b", "4097"),
        ("##a:b", "2"),
        ("a:../b", "1"),
        ("", "1"),
    ] {
        let bytes = record(
            "surface_scatter",
            "amber:flowers",
            &[("block", "a:b"), ("on", host), ("attempts", attempts)],
        );
        assert!(Assets::default().scan(&bytes, "amber", data_only).is_err());
    }
    Ok(())
}
