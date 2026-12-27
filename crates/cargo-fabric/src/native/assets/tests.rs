use super::*;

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
