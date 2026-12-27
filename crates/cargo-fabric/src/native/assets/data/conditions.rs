//! Convert the closed condition grammar to the matching built-in Fabric codecs.
//! Validate again at the native file boundary before emitting the pack.
use super::identifier;
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(super) fn condition(raw: &str) -> Result<Value> {
    predicate(&serde_json::from_str(raw)?, 1, &mut 64, false)
}

pub(super) fn overlay(node: &Value) -> Result<Value> {
    predicate(node, 1, &mut 64, true)
}

fn predicate(node: &Value, level: u8, remaining: &mut u8, mods_only: bool) -> Result<Value> {
    ensure!(
        level <= 8 && *remaining > 0,
        "resource condition exceeds eight levels or 64 predicates"
    );
    *remaining -= 1;
    let Some([Value::String(op), Value::Array(args)]) = node.as_array().map(Vec::as_slice) else {
        bail!("expected a resource condition operator and arguments");
    };
    ensure!(!args.is_empty(), "missing arguments for {op}");
    match op.as_str() {
        "All" | "Any" => {
            let mut values = Vec::with_capacity(args.len().min(64));
            for child in args {
                values.push(predicate(child, level + 1, remaining, mods_only)?);
            }
            let kind = if op == "All" {
                "fabric:and"
            } else {
                "fabric:or"
            };
            Ok(json!({"condition":kind,"values":values}))
        }
        "Not" => {
            ensure!(args.len() == 1, "Not requires exactly one condition");
            Ok(negate(predicate(
                &args[0],
                level + 1,
                remaining,
                mods_only,
            )?))
        }
        "RegistryContains" | "TagsExist" if !mods_only => {
            let registry = args[0].as_str().context("expected a registry id")?;
            identifier(registry)?;
            let kind = if op == "TagsExist" {
                "fabric:tags_populated"
            } else {
                "fabric:registry_contains"
            };
            let ids = ids(&args[1..], false)?;
            Ok(json!({"condition":kind,"registry":registry,"values":ids}))
        }
        "FeaturesEnabled" if !mods_only => {
            Ok(json!({"condition":"fabric:features_enabled","features":ids(args,false)?}))
        }
        "AllMods" | "AnyMods" | "NoMods" => {
            let kind = if op == "AllMods" {
                "fabric:all_mods_loaded"
            } else {
                "fabric:any_mods_loaded"
            };
            let test = json!({"condition":kind,"values":ids(args,true)?});
            Ok(if op == "NoMods" { negate(test) } else { test })
        }
        _ => bail!("unknown resource condition {op}"),
    }
}

fn negate(value: Value) -> Value {
    json!({"condition":"fabric:not","value":value})
}

fn ids(args: &[Value], mods: bool) -> Result<&[Value]> {
    ensure!(
        (1..=64).contains(&args.len()),
        "expected 1..=64 condition IDs"
    );
    let mut seen = BTreeSet::new();
    for arg in args {
        let id = arg.as_str().context("expected a condition ID")?;
        if mods {
            ensure!(
                (2..=64).contains(&id.len())
                    && id.as_bytes()[0].is_ascii_lowercase()
                    && id.bytes().all(|b| b.is_ascii_lowercase()
                        || b.is_ascii_digit()
                        || matches!(b, b'_' | b'-')),
                "invalid Fabric mod ID {id}"
            );
        } else {
            identifier(id)?;
        }
        ensure!(seen.insert(id), "duplicate condition ID {id}");
    }
    Ok(args)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compose_real_fabric_codecs() -> Result<()> {
        assert_eq!(
            condition(
                r#"["All",[
            ["FeaturesEnabled",["minecraft:vanilla"]],
            ["Not",[["Any",[
                ["RegistryContains",["minecraft:block","minecraft:dirt","minecraft:snow"]],
                ["TagsExist",["minecraft:item","amber:gems"]]
            ]]]]
        ]]"#
            )?,
            json!({"condition":"fabric:and","values":[
                {"condition":"fabric:features_enabled","features":["minecraft:vanilla"]},
                {"condition":"fabric:not","value":{"condition":"fabric:or","values":[
                    {"condition":"fabric:registry_contains","registry":"minecraft:block","values":["minecraft:dirt","minecraft:snow"]},
                    {"condition":"fabric:tags_populated","registry":"minecraft:item","values":["amber:gems"]}
                ]}}
            ]})
        );
        Ok(())
    }
    #[test]
    fn reject_malformed_operators_and_invalid_registry_ids() {
        for bad in [
            r#"["Never",["example"]]"#,
            r#"["Any",[]]"#,
            r#"["All",["example"]]"#,
            r#"["Not",[["AllMods",["ab"]],["AnyMods",["cd"]]]]"#,
            r#"["RegistryContains",["minecraft:item"]]"#,
            r##"["TagsExist",["minecraft:item","#amber:tag"]]"##,
            r#"["RegistryContains",["bad","minecraft:item"]]"#,
            r#"["RegistryContains",["minecraft:item","a:x","a:x"]]"#,
            r#"["FeaturesEnabled",[false]]"#,
            r#"["AllMods",["ab"],"extra"]"#,
        ] {
            assert!(condition(bad).is_err(), "{bad}");
        }
        let leaf = json!(["NoMods", ["absent"]]);
        assert!(condition(&json!(["Any", vec![leaf.clone(); 64]]).to_string()).is_err());
        let deep = (0..8).fold(leaf, |prior, _| json!(["Not", [prior]]));
        assert!(condition(&deep.to_string()).is_err());
    }
}
