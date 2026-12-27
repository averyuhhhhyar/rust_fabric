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
        true,
        true,
    )?;
    assert_eq!(assets.paths().len(), 4);
    assets.package(&mut merged)?;
    let mut reordered = Assets::default();
    reordered.scan(&gem, "amber", true, false)?;
    reordered.scan(&pet, "amber", false, true)?;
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
        true,
        false,
    )?;
    assets.scan(
        &record("item", "amber:tool", &[("handheld", "amber:item/axe")]),
        "amber",
        true,
        false,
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
            Assets::default().scan(&bad, "amber", true, true).is_err(),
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
        record("block", "amber:a", &[("en_us", "A")]),
        [item(&[("en_us", "A")]), item(&[("en_us", "B")])].concat(),
        [
            record("item", "amber:x/a", &[("en_us", "A")]),
            record("item", "amber:x.a", &[("en_us", "B")]),
        ]
        .concat(),
    ] {
        assert!(Assets::default().scan(&bad, "amber", true, true).is_err());
    }
    assert!(
        Assets::default()
            .scan(&item(&[("en_us", "A")]), "amber", false, true)
            .is_err()
    );
}

#[test]
fn reject_overwriting_authored_assets() -> Result<()> {
    let mut assets = Assets::default();
    assets.scan(
        &item(&[("en_us", "Gem"), ("texture", "amber:item/gem")]),
        "amber",
        true,
        false,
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
