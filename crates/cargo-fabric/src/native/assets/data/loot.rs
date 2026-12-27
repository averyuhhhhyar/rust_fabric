//! One native loot-table declaration maps to one vanilla pool.
use super::{Fields, identifier};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};

type Count = (u8, u8);
type Entry = (Option<String>, u16, Count);

fn number((min, max): Count, limit: u8) -> Result<Value> {
    ensure!(
        min > 0 && min <= max && max <= limit,
        "invalid loot range {min}..={max}"
    );
    Ok(if min == max {
        json!(min)
    } else {
        json!({"type":"minecraft:uniform","min":min,"max":max})
    })
}

pub(super) fn table(id: &str, fields: &mut Fields<'_>) -> Result<Value> {
    let kind = match fields.remove("context") {
        Some("Chest") => "minecraft:chest",
        Some("Empty") => "minecraft:empty",
        _ => bail!("missing or invalid loot context for {id}"),
    };
    let rolls = number(
        serde_json::from_str(fields.remove("rolls").unwrap_or("[1,1]"))?,
        64,
    )?;
    let raw: Vec<Entry> =
        serde_json::from_str(fields.remove("entries").context("expected loot entries")?)?;
    ensure!(fields.is_empty(), "unexpected loot options");
    ensure!(
        (1..=64).contains(&raw.len()),
        "expected 1..=64 loot entries"
    );
    let mut entries = Vec::with_capacity(raw.len());
    for (item, weight, count) in raw {
        ensure!(weight > 0, "expected positive loot weight");
        let mut entry = if let Some(name) = item {
            identifier(&name)?;
            ensure!(name != "minecraft:air", "use Empty instead of air");
            let mut entry = json!({"type":"minecraft:item","name":name});
            if count != (1, 1) {
                entry["modifier"] = json!({"type":"minecraft:set_count","count":number(count,99)?});
            }
            entry
        } else {
            ensure!(count == (1, 1), "empty loot cannot have a count");
            json!({"type":"minecraft:empty"})
        };
        if weight != 1 {
            entry["weight"] = json!(weight);
        }
        entries.push(entry);
    }
    Ok(json!({"type":kind,"random_sequence":id,"pools":[{"rolls":rolls,"entries":entries}]}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emit_weighted_draws_and_counts() -> Result<()> {
        let data = table(
            "a:reward",
            &mut Fields::from([
                ("context", "Chest"),
                ("rolls", "[1,3]"),
                ("entries", r#"[["a:bar",2,[2,4]],[null,1,[1,1]]]"#),
            ]),
        )?;
        assert_eq!(
            data,
            json!({"type":"minecraft:chest","random_sequence":"a:reward","pools":[{
                "rolls":{"type":"minecraft:uniform","min":1,"max":3},
                "entries":[{"type":"minecraft:item","name":"a:bar","weight":2,
                   "modifier":{"type":"minecraft:set_count","count":{"type":"minecraft:uniform","min":2,"max":4}}},
                   {"type":"minecraft:empty"}]
            }]})
        );
        Ok(())
    }

    #[test]
    fn reject_malformed_pool_records() {
        for raw in [
            "[]",
            "[[null,1,[1,2]]]",
            "[[null,0,[1,1]]]",
            r#"[["invalid",1,[1,1]]]"#,
            r#"[["a:bar",1,[0,2]]]"#,
            r#"[["a:bar",1,[2,1]]]"#,
            r#"[["minecraft:air",1,[1,1]]]"#,
        ] {
            assert!(
                table(
                    "a:reward",
                    &mut Fields::from([("context", "Empty"), ("entries", raw)])
                )
                .is_err(),
                "{raw}"
            );
        }
        assert!(number((64, 65), 64).is_err());
    }
}
