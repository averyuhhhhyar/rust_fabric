//! Emit ordinary 26.4.1 data files. No recipe parsing, registry snapshot or
//! listener is needed at startup. Minecraft resolves IDs and tags on reload.
use super::{Assets, identifier};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

mod advancements;
mod conditions;
mod ingredients;
mod loot;
mod overlays;
mod packs;
mod worldgen;

type Fields<'a> = BTreeMap<&'a str, &'a str>;

pub(super) fn tag_file(ids: &BTreeSet<String>) -> Result<Vec<u8>> {
    let bytes = serde_json::to_vec(&json!({"values":ids}))?;
    ensure!(
        bytes.len() <= super::MAX_FILE,
        "generated mining tag exceeds 8 MiB"
    );
    Ok(bytes)
}

impl Assets {
    // These are the only permitted foreign paths. Contributions add IDs
    // owned by this mod. Never replace vanilla or another mod's members.
    pub(super) fn mining_tags(&mut self, id: &str, rule: &str) -> Result<()> {
        let (tool, tier) = rule
            .split_once(':')
            .map_or((rule, None), |(tool, tier)| (tool, Some(tier)));
        ensure!(
            matches!(tool, "pickaxe" | "axe" | "shovel" | "hoe"),
            "unknown mining tool for {id}"
        );
        let mut contribute = |name: String| {
            let path = format!("data/minecraft/tags/block/{name}.json");
            self.mining.entry(path).or_default().insert(id.to_owned());
        };
        if let Some(tier) = tier {
            ensure!(
                matches!(tier, "stone" | "iron" | "diamond"),
                "unknown mining tier for {id}"
            );
            contribute(format!("needs_{tier}_tool"));
        }
        contribute(format!("mineable/{tool}"));
        Ok(())
    }

    pub(super) fn block_loot(
        &mut self,
        id: &str,
        mut options: Fields<'_>,
        paired: bool,
    ) -> Result<()> {
        let (owner, path) = identifier(id)?;
        ensure!(!path.ends_with(".json"), "omit the loot table extension");
        let drop = options.remove("drop").context("missing drop")?;
        let count = options.remove("drop_count").unwrap_or("1").parse::<u8>()?;
        let silk = options
            .remove("silk_touch")
            .unwrap_or("false")
            .parse::<bool>()?;
        ensure!(options.is_empty(), "unknown loot options");
        ensure!((1..=99).contains(&count), "drop count outside 1..=99");
        let item = if drop == "self" { id } else { drop };
        validate(item, false)?;
        ensure!(
            paired || (!silk && item != id),
            "returning the block requires a registered block item"
        );
        let mut entry = json!({"type":"minecraft:item","name":item});
        if count > 1 {
            entry["modifier"] = json!([
                {"type":"minecraft:set_count","count":count},
                {"type":"minecraft:explosion_decay"}
            ]);
        }
        if silk {
            entry = json!({"type":"minecraft:alternatives","children":[
                {"condition":"minecraft:tool/can_silk_touch","type":"minecraft:item","name":id},
                entry
            ]});
        }
        let mut pool = json!({"rolls":1,"entries":[entry]});
        if count == 1 {
            pool["condition"] = json!({"type":"minecraft:survives_explosion"});
        }
        self.add_json(
            format!("data/{owner}/loot_table/blocks/{path}.json"),
            json!({
                "type":"minecraft:block",
                "random_sequence":format!("{owner}:blocks/{path}"),
                "pools":[pool]
            }),
        )
    }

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
        if kind == "builtin_pack" {
            return self.builtin_pack(id, path, options);
        }
        if kind == "pack_overlays" {
            return self.overlays(owner, path, options);
        }
        let condition = if matches!(kind, "advancement" | "recipe" | "loot_table") {
            options
                .remove("when")
                .map(conditions::condition)
                .transpose()?
        } else {
            None
        };
        let conditional = |mut data: Value| {
            if let Some(load) = &condition {
                data["fabric:load_conditions"] = json!([load]);
            }
            data
        };
        if kind == "loot_table" {
            return self.add_json(
                format!("data/{owner}/loot_table/{path}.json"),
                conditional(loot::table(id, &mut options)?),
            );
        }
        if matches!(kind, "ore" | "surface_scatter") {
            let (feature, placed) = if kind == "ore" {
                worldgen::ore(id, &mut options)?
            } else {
                worldgen::surface(id, &mut options)?
            };
            self.add_json(
                format!("data/{owner}/worldgen/feature/{path}.json"),
                feature,
            )?;
            return self.add_json(
                format!("data/{owner}/worldgen/placed_feature/{path}.json"),
                placed,
            );
        }
        if kind == "flat_dimension" {
            return self.add_json(
                format!("data/{owner}/dimension/{path}.json"),
                worldgen::flat(&mut options)?,
            );
        }
        if kind == "advancement" {
            let data = advancements::build(id, &mut options)?;
            ensure!(options.is_empty(), "unexpected advancement options");
            self.add_json(
                format!("data/{owner}/advancement/{path}.json"),
                conditional(data),
            )
        } else if kind == "recipe" {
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
                    conditional(advancement(id, ingredient)),
                )?;
            }
            self.add_json(
                format!("data/{owner}/recipe/{path}.json"),
                conditional(recipe),
            )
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
        let raw = fields
            .remove("ingredients")
            .context("missing ingredients")?;
        let inputs: Vec<Value> = serde_json::from_str(raw)?;
        ensure!(
            (1..=9).contains(&inputs.len()),
            "expected 1..=9 ingredients"
        );
        let items = inputs
            .iter()
            .map(ingredients::one)
            .collect::<Result<Vec<_>>>()?;
        Ok(json!({"type":"minecraft:crafting_shapeless","ingredients":items,"result":result}))
    } else if let Some(item) = fields.remove("smelting") {
        let item = ingredients::single(item)?;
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
        let item = ingredients::single(item)?;
        Ok(json!({"type":"minecraft:stonecutting","ingredient":item,"result":result}))
    }
}

fn shaped(rows: &[String], raw: &str) -> Result<BTreeMap<char, Value>> {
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
    let pairs: Vec<(char, Value)> = serde_json::from_str(raw)?;
    let mut key = BTreeMap::new();
    for (symbol, ingredient) in pairs {
        ensure!(symbol.is_ascii_graphic(), "invalid symbol {symbol:?}");
        let ingredient = ingredients::one(&ingredient)?;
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
