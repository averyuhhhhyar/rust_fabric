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
    assert_eq!(assets.models.len(), 3);
    let model =
        |path: &str| serde_json::from_slice::<serde_json::Value>(&assets.models[path]).unwrap();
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
        serde_json::from_slice::<serde_json::Value>(&assets.models[state])?,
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
