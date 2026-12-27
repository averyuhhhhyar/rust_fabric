//! Decode selected recipe inputs against Fabric Recipe API v1.
//! Validate both the grammar and its cost again at the native file boundary.
use super::validate;
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};

pub(super) fn single(raw: &str) -> Result<Value> {
    if raw.starts_with('[') {
        one(&serde_json::from_str(raw)?)
    } else {
        validate(raw, true)?;
        Ok(json!(raw))
    }
}

pub(super) fn one(value: &Value) -> Result<Value> {
    build(value, 0, &mut 64)
}

fn build(value: &Value, depth: u8, budget: &mut u8) -> Result<Value> {
    ensure!(
        depth <= 8 && *budget > 0,
        "ingredient exceeds eight levels or 64 terms"
    );
    *budget -= 1;
    if let Some(id) = value.as_str() {
        validate(id, true)?;
        return Ok(value.clone());
    }
    let terms = value.as_array().context("expected ingredient expression")?;
    let (op, args) = terms.split_first().context("empty ingredient")?;
    let mut nested = |arg: &Value| build(arg, depth + 1, budget);
    let kind = op.as_str().context("missing ingredient operator")?;
    Ok(match (kind, args) {
        ("AnyOf" | "AllOf", args) if (2..=16).contains(&args.len()) => {
            let id = if kind == "AnyOf" {
                "fabric:any"
            } else {
                "fabric:all"
            };
            let terms = args.iter().map(nested).collect::<Result<Vec<_>>>()?;
            json!({"fabric:type":id,"ingredients":terms})
        }
        ("Except", [base, excluded]) => json!({
            "fabric:type":"fabric:difference","base":nested(base)?,"subtracted":nested(excluded)?
        }),
        ("Components", [base, patch]) => json!({
            "fabric:type":"fabric:components","base":nested(base)?,"components":components(patch)?
        }),
        _ => bail!("invalid ingredient operator or arity for {kind}"),
    })
}

fn components(raw: &Value) -> Result<Value> {
    let mut out = json!({});
    let entries = raw.as_array().context("expected ingredient components")?;
    ensure!(
        (1..=4).contains(&entries.len()),
        "expected one to four components"
    );
    for item in entries {
        let [Value::String(name), value] = item
            .as_array()
            .context("expected component pair")?
            .as_slice()
        else {
            bail!("invalid ingredient component pair");
        };
        let id = match name.as_str() {
            "glint" if value.is_boolean() => "minecraft:enchantment_glint_override",
            "damage"
                if value
                    .as_i64()
                    .is_some_and(|n| (0..=i32::MAX as i64).contains(&n)) =>
            {
                "minecraft:damage"
            }
            "max_damage"
                if value
                    .as_i64()
                    .is_some_and(|n| (1..=i32::MAX as i64).contains(&n)) =>
            {
                "minecraft:max_damage"
            }
            "max_stack_size" if value.as_i64().is_some_and(|n| (1..=99).contains(&n)) => {
                "minecraft:max_stack_size"
            }
            _ => bail!("invalid ingredient component {name}"),
        };
        ensure!(
            out.get(id).is_none(),
            "duplicate ingredient component {name}"
        );
        out[id] = value.clone();
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_inputs_emit_fabric_recipes() -> Result<()> {
        let input = json!([
            "Except",
            ["AnyOf", "#m:a", "m:t"],
            [
                "AllOf",
                "m:t",
                ["Components", "m:t", [["damage", 2], ["glint", false]]]
            ]
        ]);
        assert_eq!(
            one(&input)?,
            json!({
                "fabric:type":"fabric:difference",
                "base":{"fabric:type":"fabric:any","ingredients":["#m:a","m:t"]},
                "subtracted":{"fabric:type":"fabric:all","ingredients":[
                    "m:t",{"fabric:type":"fabric:components","base":"m:t",
                        "components":{"minecraft:damage":2,"minecraft:enchantment_glint_override":false}}
                ]}
            })
        );
        assert_eq!(one(&input)?, single(&input.to_string())?);
        assert_eq!(single("#m:a")?, json!("#m:a"));
        Ok(())
    }

    #[test]
    fn rejects_excessive_or_malformed_inputs() {
        for value in [
            json!([]),
            json!(["AnyOf", "m:a"]),
            json!(["Except", "m:a", "m:b", "m:c"]),
            json!(["AnyOf", "m:a", "minecraft:air"]),
            json!(["unknown", "m:a", "m:b"]),
            json!(["Components", "m:a", [["damage", 1], ["damage", 2]]]),
            json!(["Components", "m:a", [["max_damage", 0]]]),
            json!(["Components", "m:a", [["damage", 1.5]]]),
            json!(["Components", "m:a", [["max_stack_size", 100]]]),
            json!(["Components", "m:a", [["glint", 1]]]),
            json!(["Components", "m:a", [["damage", -1]]]),
            json!(["Components", "m:a", []]),
            json!({"fabric:type":"fabric:any"}),
        ] {
            assert!(one(&value).is_err(), "{value}");
        }
        let mut deep = json!("m:a");
        for _ in 0..8 {
            deep = json!(["AnyOf", "m:b", deep]);
        }
        assert!(one(&deep).is_ok());
        assert!(one(&json!(["AnyOf", "m:b", deep])).is_err());
        let mut wide = json!("m:a");
        for _ in 0..3 {
            wide = json!(["AnyOf", wide, wide, wide, wide]);
        }
        assert!(one(&wide).is_err());
    }
}
