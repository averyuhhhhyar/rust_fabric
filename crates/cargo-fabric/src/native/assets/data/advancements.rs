//! Convert linked literals into vanilla data. The game evaluates triggers and
//! Fabric API evaluates resource conditions on each server data reload.
use super::{Fields, identifier, list, validate};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn condition(raw: &str) -> Result<Value> {
    let (mode, ids): (String, Vec<String>) = serde_json::from_str(raw)?;
    ensure!((1..=64).contains(&ids.len()), "expected 1..=64 mod IDs");
    let mut seen = BTreeSet::new();
    for id in &ids {
        ensure!(
            (2..=64).contains(&id.len())
                && id.as_bytes()[0].is_ascii_lowercase()
                && id.bytes().all(|b| b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || matches!(b, b'_' | b'-')),
            "invalid Fabric mod ID {id}"
        );
        ensure!(seen.insert(id), "duplicate mod ID {id}");
    }
    let kind = match mode.as_str() {
        "AllMods" => "fabric:all_mods_loaded",
        "AnyMods" | "NoMods" => "fabric:any_mods_loaded",
        _ => bail!("unknown resource condition {mode}"),
    };
    let test = json!({"condition":kind,"values":ids});
    if mode == "NoMods" {
        Ok(json!({"condition":"fabric:not","value":test}))
    } else {
        Ok(test)
    }
}

fn trigger(kind: &str, id: Option<&str>) -> Result<Value> {
    let Some(id) = id else {
        return match kind {
            "Impossible" => Ok(json!({"trigger":"minecraft:impossible"})),
            "Tick" => Ok(json!({"trigger":"minecraft:tick"})),
            _ => bail!("missing target for {kind}"),
        };
    };
    if matches!(kind, "HasItem" | "Consumes" | "Places") {
        validate(id, true)?;
    } else {
        identifier(id)?;
    }
    let (name, conditions) = match kind {
        "HasItem" => ("inventory_changed", json!({"items":[{"items":id}]})),
        "Consumes" => ("consume_item", json!({"item":{"items":id}})),
        "Places" => (
            "placed_block",
            json!({"location":{"type":"minecraft:match_block","blocks":id}}),
        ),
        "Kills" => (
            "player_killed_entity",
            json!({"entity":{
                "type":"minecraft:entity_properties","entity":"this",
                "predicate":{"minecraft:entity_type":id}
            }}),
        ),
        "EntersDimension" => ("changed_dimension", json!({"to":id})),
        "Unlocks" => ("recipe_unlocked", json!({"recipes":id})),
        _ => bail!("invalid trigger or unexpected target for {kind}"),
    };
    Ok(json!({"trigger":format!("minecraft:{name}"),"conditions":conditions}))
}

fn text(fields: &mut Fields<'_>, name: &str, key: &str) -> Result<Value> {
    let literal = fields
        .remove(name)
        .with_context(|| format!("missing {name}"))?;
    ensure!(!literal.trim().is_empty(), "empty {name}");
    if let Some(translation) = fields.remove(key) {
        ensure!(!translation.trim().is_empty(), "empty {key}");
        Ok(json!({"translate":translation,"fallback":literal}))
    } else {
        Ok(json!({"text":literal}))
    }
}

fn display(icon: &str, fields: &mut Fields<'_>) -> Result<Value> {
    validate(icon, false)?;
    let mut data = json!({
        "icon":{"id":icon},
        "title":text(fields,"title","title_key")?,
        "description":text(fields,"description","description_key")?,
    });
    if let Some(frame) = fields.remove("frame") {
        ensure!(
            matches!(frame, "goal" | "challenge" | "task"),
            "invalid frame"
        );
        data["frame"] = json!(frame);
    }
    if let Some(bg) = fields.remove("background") {
        identifier(bg)?;
        data["background"] = json!(bg);
    }
    for (field, name) in [
        ("toast", "show_toast"),
        ("announce", "announce_to_chat"),
        ("hidden", "hidden"),
    ] {
        if let Some(raw) = fields.remove(field) {
            data[name] = json!(raw.parse::<bool>()?);
        }
    }
    Ok(data)
}

pub(super) fn build(id: &str, fields: &mut Fields<'_>) -> Result<Value> {
    let raw = fields.remove("criteria").context("missing criteria")?;
    type Criterion = (String, (String, Option<String>));
    let entries: Vec<Criterion> = serde_json::from_str(raw)?;
    ensure!(
        (1..=128).contains(&entries.len()),
        "expected 1..=128 criteria"
    );
    let mut criteria = BTreeMap::new();
    for (name, (kind, target)) in entries {
        ensure!(
            (1..=128).contains(&name.len())
                && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'),
            "invalid criterion {name}"
        );
        let value = trigger(&kind, target.as_deref())?;
        ensure!(
            criteria.insert(name, value).is_none(),
            "duplicate criterion"
        );
    }
    let mut data = json!({"criteria":criteria});
    // Vanilla's default is AND. Explicit requirements are AND of OR groups.
    if let Some(raw) = fields.remove("requirements") {
        let groups: Vec<Vec<String>> = serde_json::from_str(raw)?;
        ensure!(
            (1..=128).contains(&groups.len()),
            "expected 1..=128 requirement groups"
        );
        let mut covered = BTreeSet::new();
        for group in &groups {
            ensure!(!group.is_empty(), "empty requirement group");
            let mut seen = BTreeSet::new();
            for name in group {
                ensure!(criteria.contains_key(name), "unknown criterion {name}");
                ensure!(
                    seen.insert(name),
                    "duplicate criterion in requirement group"
                );
                covered.insert(name);
            }
        }
        ensure!(
            covered.len() == criteria.len(),
            "requirements omit a criterion"
        );
        data["requirements"] = json!(groups);
    }
    if let Some(parent) = fields.remove("parent") {
        identifier(parent)?;
        ensure!(parent != id, "advancement cannot be its own parent");
        data["parent"] = json!(parent);
    }
    if let Some(icon) = fields.remove("icon") {
        data["display"] = display(icon, fields)?;
    }
    if fields.contains_key("recipes") {
        let recipes = list(fields, "recipes", 128)?;
        let mut seen = BTreeSet::new();
        for recipe in &recipes {
            identifier(recipe)?;
            ensure!(seen.insert(recipe), "duplicate recipe reward {recipe}");
        }
        data["rewards"]["recipes"] = json!(recipes);
    }
    if let Some(xp) = fields.remove("experience") {
        let amount = xp.parse::<i32>()?;
        ensure!(amount >= 0, "negative experience reward");
        data["rewards"]["experience"] = json!(amount);
    }
    Ok(data)
}
