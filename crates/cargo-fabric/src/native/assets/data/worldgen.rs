//! Vanilla world generation records emitted from linked Rust declarations.
use super::{Fields, identifier};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};

pub(super) fn flat(fields: &mut Fields<'_>) -> Result<Value> {
    let biome = fields.remove("biome").context("missing dimension biome")?;
    identifier(biome)?;
    let layers: Vec<(u16, String)> = serde_json::from_str(
        fields
            .remove("layers")
            .context("missing dimension layers")?,
    )?;
    let features = fields
        .remove("features")
        .unwrap_or("false")
        .parse::<bool>()
        .context("invalid dimension features flag")?;
    ensure!(fields.is_empty(), "unexpected dimension option");
    ensure!(!layers.is_empty(), "empty flat dimension");
    let mut height = 0;
    let mut stack = Vec::new();
    for (amount, block) in layers {
        identifier(&block)?;
        height += u32::from(amount);
        ensure!(
            amount > 0 && height <= 384,
            "expected positive layers within the Overworld height"
        );
        stack.push(json!({"height": amount, "block": block}));
    }
    Ok(json!({
        "type": "minecraft:overworld",
        "generator": {
            "type": "minecraft:flat",
            "settings": {
                "biome": biome,
                "layers": stack,
                "structure_overrides": [],
                "features": features,
                "lakes": false,
            }
        }
    }))
}

pub(super) fn ore(id: &str, fields: &mut Fields<'_>) -> Result<(Value, Value)> {
    let block = fields.remove("block").context("missing ore block")?;
    let replaces = fields
        .remove("replaces")
        .context("missing ore replacement target")?;
    identifier(block)?;
    let target = if let Some(tag) = replaces.strip_prefix('#') {
        identifier(tag)?;
        json!({"predicate_type":"minecraft:tag_match", "tag":tag})
    } else {
        identifier(replaces)?;
        json!({"predicate_type":"minecraft:block_match", "block":replaces})
    };
    let size: u16 = fields.remove("size").context("missing ore size")?.parse()?;
    let attempts = attempts(fields)?;
    let (min, max) = fields
        .remove("height")
        .context("missing ore height")?
        .split_once("..=")
        .context("expected inclusive height range")?;
    let min: i32 = min.parse()?;
    let max: i32 = max.parse()?;
    let discard: f32 = fields.remove("discard_air").unwrap_or("0").parse()?;
    ensure!(fields.is_empty(), "unexpected ore option");
    ensure!((1..=64).contains(&size), "ore size must be in 1..=64");
    ensure!(
        (-2032..=2031).contains(&min) && (min..=2031).contains(&max),
        "ore height must fit the supported build range"
    );
    ensure!(
        (0.0..=1.0).contains(&discard),
        "discard_air must be in 0..=1"
    );
    let feature = json!({
        "type":"minecraft:ore",
        "targets":[{"target":target, "state":block}],
        "size":size,
        "discard_chance_on_air_exposure":discard
    });
    let placed = json!({
        "feature":id,
        "placement":[
            {"type":"minecraft:count", "count":attempts},
            {"type":"minecraft:in_square"},
            {"type":"minecraft:height_range", "height":{
                "type":"minecraft:uniform",
                "min_inclusive":{"absolute":min},
                "max_inclusive":{"absolute":max}
            }},
            {"type":"minecraft:biome"}
        ]
    });
    Ok((feature, placed))
}

fn attempts(fields: &mut Fields<'_>) -> Result<u16> {
    let attempts: u16 = fields
        .remove("attempts")
        .context("missing placement attempts")?
        .parse()?;
    ensure!(
        (1..=4096).contains(&attempts),
        "placement attempts must be in 1..=4096"
    );
    Ok(attempts)
}

pub(super) fn surface(id: &str, fields: &mut Fields<'_>) -> Result<(Value, Value)> {
    let block = fields.remove("block").context("missing surface block")?;
    identifier(block)?;
    let on = fields
        .remove("on")
        .context("missing supporting block or tag")?;
    let substrate = if let Some(tag) = on.strip_prefix('#') {
        identifier(tag)?;
        json!({"type":"minecraft:matching_block_tag","tag":tag,"offset":[0,-1,0]})
    } else {
        identifier(on)?;
        json!({"type":"minecraft:matching_blocks","blocks":[on],"offset":[0,-1,0]})
    };
    let attempts = attempts(fields)?;
    ensure!(fields.is_empty(), "unexpected surface option");
    // Use the vanilla survival check and additionally require clear air
    // above the origin. Tall plants must not replace an adjacent fluid.
    let clear = |y: i32| json!({"type":"minecraft:matching_blocks","blocks":["minecraft:air"],"offset":[0,y,0]});
    let feature = json!({
        "type":"minecraft:simple_block",
        "to_place":{"id":block}
    });
    let placed = json!({
        "feature":id,
        "placement":[
            {"type":"minecraft:count","count":attempts},
            {"type":"minecraft:in_square"},
            {"type":"minecraft:heightmap","heightmap":"WORLD_SURFACE_WG"},
            {"type":"minecraft:block_predicate_filter","predicate":{
                "type":"minecraft:all_of","predicates":[clear(0),clear(1),substrate]
            }},
            {"type":"minecraft:biome"}
        ]
    });
    Ok((feature, placed))
}
