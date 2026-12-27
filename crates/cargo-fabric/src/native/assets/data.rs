//! Emit ordinary 26.4.1 data files. No recipe parsing, registry snapshot or
//! listener is needed at startup. Minecraft resolves IDs and tags on reload.
use super::{Assets, identifier};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

type Fields<'a> = BTreeMap<&'a str, &'a str>;

impl Assets {
    pub(super) fn data(&mut self, kind: &str, id: &str, fields: &[(String, String)]) -> Result<()> {
        let (owner, path) = identifier(id)?;
        ensure!(!path.ends_with(".json"), "omit the data file extension");
        let mut options = Fields::new();
        for (name, value) in fields {
            ensure!(
                options.insert(name, value).is_none(),
                "duplicate option {name}"
            );
        }
        if kind == "recipe" {
            let unlock = options.remove("unlock");
            let recipe = recipe(&mut options)?;
            ensure!(
                options.is_empty(),
                "mixed recipe forms or unexpected fields"
            );
            if let Some(ingredient) = unlock {
                validate(ingredient, true)?;
                self.add_json(
                    format!("data/{owner}/advancement/recipes/misc/{path}.json"),
                    advancement(id, ingredient),
                )?;
            }
            self.add_json(format!("data/{owner}/recipe/{path}.json"), recipe)
        } else {
            let registry = kind.strip_suffix("_tag").context("unknown tag kind")?;
            let values = list(&mut options, "values", 256)?;
            ensure!(options.is_empty(), "unexpected tag options");
            let mut members = BTreeSet::new();
            for value in &values {
                identifier(value.strip_prefix('#').unwrap_or(value))?;
                ensure!(
                    value.strip_prefix('#') != Some(id),
                    "tag cannot include itself"
                );
                ensure!(members.insert(value), "duplicate tag member {value}");
            }
            self.add_json(
                format!("data/{owner}/tags/{registry}/{path}.json"),
                json!({"values": values}),
            )
        }
    }
}

fn validate(value: &str, tags: bool) -> Result<()> {
    let id = if tags {
        value.strip_prefix('#').unwrap_or(value)
    } else {
        value
    };
    identifier(id)?;
    ensure!(value != "minecraft:air", "air cannot represent a stack");
    Ok(())
}

fn list(fields: &mut Fields<'_>, name: &str, max: usize) -> Result<Vec<String>> {
    let raw = fields
        .remove(name)
        .with_context(|| format!("missing {name}"))?;
    let values: Vec<String> = serde_json::from_str(raw)?;
    ensure!(
        (1..=max).contains(&values.len()),
        "expected 1..={max} {name}"
    );
    Ok(values)
}

fn recipe(fields: &mut Fields<'_>) -> Result<Value> {
    let id = fields.remove("result").context("missing recipe result")?;
    validate(id, false)?;
    let count = fields.remove("count").unwrap_or("1").parse::<u8>()?;
    ensure!((1..=99).contains(&count), "result count outside 1..=99");
    let result = json!({"id": id, "count": count});
    if let Some(raw) = fields.remove("pattern") {
        let pattern: Vec<String> = serde_json::from_str(raw)?;
        let key = shaped(
            &pattern,
            fields.remove("key").context("missing recipe key")?,
        )?;
        Ok(json!({"type":"minecraft:crafting_shaped","pattern":pattern,"key":key,"result":result}))
    } else if fields.contains_key("ingredients") {
        let items = list(fields, "ingredients", 9)?;
        for item in &items {
            validate(item, true)?;
        }
        Ok(json!({"type":"minecraft:crafting_shapeless","ingredients":items,"result":result}))
    } else if let Some(item) = fields.remove("smelting") {
        validate(item, true)?;
        let xp = fields.remove("experience").unwrap_or("0").parse::<f32>()?;
        let time = fields
            .remove("cooking_time")
            .unwrap_or("200")
            .parse::<i32>()?;
        ensure!(
            xp.is_finite() && xp >= 0.0,
            "expected finite non-negative experience"
        );
        ensure!(time > 0, "expected positive cooking time");
        Ok(
            json!({"type":"minecraft:smelting","ingredient":item,"experience":xp,"cookingtime":time,"result":result}),
        )
    } else {
        let item = fields
            .remove("stonecutting")
            .context("unknown recipe form")?;
        validate(item, true)?;
        Ok(json!({"type":"minecraft:stonecutting","ingredient":item,"result":result}))
    }
}

fn shaped<'a>(rows: &[String], raw: &'a str) -> Result<BTreeMap<char, &'a str>> {
    ensure!(
        (1..=3).contains(&rows.len()),
        "expected one to three pattern rows"
    );
    let width = rows[0].len();
    ensure!(
        (1..=3).contains(&width) && rows.iter().all(|r| r.is_ascii() && r.len() == width),
        "expected one to three equal-width ASCII columns"
    );
    ensure!(
        !rows[0].trim().is_empty()
            && !rows[rows.len() - 1].trim().is_empty()
            && rows.iter().any(|r| !r.starts_with(' '))
            && rows.iter().any(|r| !r.ends_with(' ')),
        "remove blank edges from recipe pattern"
    );
    let pairs: Vec<(char, &str)> = serde_json::from_str(raw)?;
    let mut key = BTreeMap::new();
    for (symbol, ingredient) in pairs {
        ensure!(symbol.is_ascii_graphic(), "invalid symbol {symbol:?}");
        validate(ingredient, true)?;
        ensure!(
            key.insert(symbol, ingredient).is_none(),
            "duplicate symbol {symbol}"
        );
    }
    let used: BTreeSet<_> = rows
        .iter()
        .flat_map(|r| r.chars())
        .filter(|&c| c != ' ')
        .collect();
    ensure!(
        used.into_iter().eq(key.keys().copied()),
        "pattern and key symbols differ"
    );
    Ok(key)
}

fn advancement(recipe: &str, item: &str) -> Value {
    json!({
        "parent":"minecraft:recipes/root",
        "criteria":{
            "has_material":{"trigger":"minecraft:inventory_changed","conditions":{"items":[{"items":item}]}},
            "has_the_recipe":{"trigger":"minecraft:recipe_unlocked","conditions":{"recipes":recipe}}
        },
        "requirements":[["has_the_recipe","has_material"]],
        "rewards":{"recipes":[recipe]}
    })
}
