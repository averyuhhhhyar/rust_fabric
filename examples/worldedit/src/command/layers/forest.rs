// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! RegionCommands.forest, GenerationCommands.forestGen and TreeGenerator.
//! Only a vanilla placed feature runs in Java. Resolve the actual keys from
//! the command level and feed its captured writes through the edit session.
use super::{
    Arguments, Call, CuboidRegion, Noise, Point, Result, StateId, Terrain, classify, edit_session,
    visit,
};
use crate::{
    Error,
    command::{
        arguments::double,
        feedback::{PURPLE, span},
    },
    edit_session::EditSession,
    regions::Selection,
};
use fabric::{
    java::{JObject, Java},
    server::commands::{Context, Position},
};
use std::sync::Arc;

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.TreePlacement",
    name = "keys",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;)Ljava/lang/String;"
)]
fn registry(java: &mut Java, level: &JObject<'_>) -> fabric::Result<String> {}

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.TreePlacement",
    name = "generate",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;Ljava/lang/String;III)Ljava/lang/String;"
)]
fn generate(
    java: &mut Java,
    level: &JObject<'_>,
    key: &str,
    x: i32,
    y: i32,
    z: i32,
) -> fabric::Result<String> {
}

const RANDOM: &str = "worldedit:random";
const PINE: &str = "worldedit:pine";

pub(in crate::command) fn tree_keys(source: &mut Context) -> fabric::Result<String> {
    let mut keys = source.with_level_java(registry)?;
    keys.push_str("worldedit:random\nworldedit:pine\n");
    Ok(keys)
}

pub(in crate::command) fn lookup<'a>(keys: &'a str, raw: &str) -> Option<&'a str> {
    keys.lines()
        .find(|key| *key == raw || key.strip_prefix("minecraft:") == Some(raw))
}

struct Change {
    at: Point,
    block: StateId,
    tag: Option<Arc<[u8]>>,
}

fn invalid() -> Error {
    Error::message("Invalid tree placement data.")
}

fn decode(row: &str) -> Result<Change> {
    let mut fields = row.split(' ');
    let mut number = || {
        fields
            .next()
            .and_then(|s| s.parse::<i32>().ok())
            .ok_or_else(invalid)
    };
    let at = Point::new(number()?, number()?, number()?);
    let block = StateId::from_raw(number()?).ok_or_else(invalid)?;
    let tag = if let Some(hex) = fields.next() {
        if fields.next().is_some()
            || !hex.is_ascii()
            || hex.is_empty()
            || !hex.len().is_multiple_of(2)
        {
            return Err(invalid());
        }
        let bytes = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| invalid()))
            .collect::<Result<Vec<_>>>()?;
        Some(Arc::from(bytes))
    } else {
        None
    };
    Ok(Change { at, block, tag })
}

fn place(edit: &mut EditSession, point: Point, key: &str) -> Result<bool> {
    // Later placements need to see previous trees, including partial
    // writes from a failed attempt and only the states that passed masks.
    edit.flush()?;
    let data = edit
        .registry()
        .0
        .with_level_java(|java, level| generate(java, level, key, point.x, point.y, point.z))?;
    let mut lines = data.lines();
    let success = match lines.next() {
        Some("1") => true,
        Some("0") => false,
        Some("unsupported") => {
            return Err(Error::message(
                "This tree requires unsupported world access.",
            ));
        }
        _ => return Err(invalid()),
    };
    let writes = lines.map(decode).collect::<Result<Vec<_>>>()?;
    for change in writes {
        edit.set_full(change.at, change.block, None, change.tag.as_ref())?;
    }
    Ok(success)
}

// WorldEdit's custom pine is generated with oak blocks, independently of
// platform trees. Check air against a compact snapshot and admitted writes.
fn pine(edit: &mut EditSession, base: Point, pos: Position, noise: &mut Noise) -> Result<bool> {
    let trunk = 3 + noise.sample(2.) as i32;
    let height = 8 + noise.sample(5.) as i32;
    let area = CuboidRegion::new(
        base - Point::new(2, 0, 2),
        base + Point::new(2, trunk + height, 2),
    )
    .bounded(pos);
    edit.flush()?;
    let (source, blocks) = edit.registry();
    let log = blocks.state(source, "oak_log", "[type]")?;
    let leaves = blocks.state(source, "oak_leaves", "[type]")?;
    let states = edit_session::read(source, area)?;
    let mut air = states
        .iter()
        .map(|&state| Ok(blocks.info(source, state)?.traits.air))
        .collect::<Result<Vec<_>>>()?;
    let mut set = |p, state| -> Result<bool> {
        let Some(i) = area.index(p) else {
            return Ok(false);
        };
        if !air[i] || !edit.queue(p, state, Some(states[i]), None)? {
            return Ok(false);
        }
        air[i] = false;
        Ok(true)
    };
    for i in 0..trunk {
        if !set(base + Point::UP * i, log)? {
            return Ok(true);
        }
    }
    let center = base + Point::UP * trunk;
    for i in 0..height {
        let at = center + Point::UP * i;
        set(at, log)?;
        let end = i == 0 || i == height - 1;
        let chance = if end { 0.6 } else { 1. };
        for (x, z) in [
            (-1, 0),
            (1, 0),
            (0, -1),
            (0, 1),
            (1, 1),
            (-1, 1),
            (1, -1),
            (-1, -1),
        ] {
            if noise.sample(1.) <= chance {
                set(at + Point::new(x, 0, z), leaves)?;
            }
        }
        if !end {
            for axis in [Point::EAST, Point::SOUTH] {
                let along = Point::new(axis.z, 0, axis.x);
                for side in [-2, 2] {
                    for j in -2..=2 {
                        if noise.sample(1.) <= 0.6 {
                            set(at + axis * side + along * j, leaves)?;
                        }
                    }
                }
            }
        }
    }
    set(center + Point::UP * height, leaves)?;
    Ok(true)
}

fn plant(call: &mut Call, region: Selection, density: f64, key: &str, keys: &str) -> Result<usize> {
    if density == 0. {
        return Ok(0);
    }
    let area = region.bounds.bounded(call.pos);
    let scan = CuboidRegion::new(area.min(), area.max() + Point::UP).bounded(call.pos);
    let states = edit_session::read(call.source, scan)?;
    let classes = classify(call, &states)?;
    let ground = states
        .iter()
        .map(|s| classes[s] != Terrain::Air)
        .collect::<Vec<_>>();
    let choices = keys
        .lines()
        .filter(|key| *key != RANDOM)
        .collect::<Vec<_>>();
    let mut count = 0;
    let mut noise = Noise::new();
    let pos = call.pos;
    call.edit(|edit| {
        visit(area, &ground, |point, _, _| {
            if !region.covers_column(point) || noise.sample(100.) > density {
                return Ok(false);
            }
            let key = if key == RANDOM {
                choices[noise.sample(choices.len() as f64) as usize]
            } else {
                key
            };
            let base = point + Point::UP;
            let success = if key == PINE {
                pine(edit, base, pos, &mut noise)?
            } else {
                place(edit, base, key)?
            };
            count += usize::from(success);
            Ok(false)
        })
    })?;
    Ok(count)
}

pub(in crate::command) fn run(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let generation = call.literal == "forestgen";
    let size = if generation {
        args.integer("[size]", 10)?
    } else {
        0
    };
    let keys = tree_keys(call.source)?;
    // Piston tries an unrecognized optional tree name as the density.
    // Convert its default "tree" only after parsing all supplied arguments.
    let key = args.peek().and_then(|s| lookup(&keys, &s.to_lowercase()));
    if key.is_some() {
        args.next();
    }
    let density = double(args.next().unwrap_or("5"), "[density]", "any double")?;
    args.finish()?;
    let key = key.or_else(|| lookup(&keys, "tree")).ok_or_else(|| {
        Error::bad_value("[type]", "Not a valid tree type: tree", "any tree type")
    })?;
    if !(0.0..=100.0).contains(&density) {
        return Err(Error::message(if generation {
            "Density must be between 0 and 100"
        } else {
            "Density must be in [0, 100]"
        }));
    }
    let region = if generation {
        call.require_world()?;
        call.check_radius(size)?;
        let center = call.origin()?;
        let offset = Point::new(size, size, size);
        CuboidRegion::new(center - offset, center + offset).into()
    } else {
        call.selection()?
    };
    let count = plant(call, region, density, key, &keys)?;
    call.source.reply_styled(&[
        span(&count.to_string(), PURPLE),
        span(" trees created.", PURPLE),
    ])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tree_registry_keeps_custom_namespaces() {
        let keys = "minecraft:oak\nworldedit:pine\n";
        assert_eq!(lookup(keys, "oak"), Some("minecraft:oak"));
        assert_eq!(lookup(keys, "minecraft:oak"), Some("minecraft:oak"));
        assert_eq!(lookup(keys, "pine"), None);
        assert_eq!(lookup(keys, "worldedit:pine"), Some(PINE));
    }
    #[test]
    fn decode_owns_coordinates_and_entity_payloads() {
        let change = decode("-21 -1 7 5 0a000000").unwrap();
        assert_eq!(change.at, Point::new(-21, -1, 7));
        assert_eq!(change.block.raw(), 5);
        assert_eq!(change.tag.as_deref(), Some(&[10, 0, 0, 0][..]));
        for row in ["-1", "0 0 0 -1", "0 0 0 1 f", "0 0 0 1 é", "0 0 0 1 00 00"] {
            assert!(decode(row).is_err());
        }
    }
}
