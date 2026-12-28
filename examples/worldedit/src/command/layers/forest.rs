// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! RegionCommands.forest, GenerationCommands.forestGen and TreeGenerator.
//! Only a vanilla placed feature runs in Java. Resolve the actual keys from
//! the command level and feed its captured writes through the edit session.
use super::{
    Arguments, Call, CuboidRegion, Noise, Point, Result, Terrain, classify, edit_session, visit,
};
use crate::command::feature::{Kind, lookup, place_masked};
use crate::function::Mask;
use crate::{
    Error,
    command::{
        arguments::double,
        feedback::{PRIMARY, span},
    },
    edit_session::EditSession,
    regions::Selection,
};
use fabric::server::commands::{Context, Position};

const RANDOM: &str = "worldedit:random";
const PINE: &str = "worldedit:pine";

pub(in crate::command) fn tree_keys(source: &mut Context) -> fabric::Result<String> {
    let mut keys = Kind::Tree.keys(source)?;
    keys.push_str("worldedit:random\nworldedit:pine\n");
    Ok(keys)
}

// WorldEdit's custom pine is generated with oak blocks, independently of
// platform trees. Check air against a compact snapshot and admitted writes.
fn pine(
    edit: &mut EditSession,
    base: Point,
    pos: Position,
    noise: &mut Noise,
    mut mask: Option<&mut Mask>,
) -> Result<bool> {
    let (trunk, height) = pine_size(noise);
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
    visit_pine(base, trunk, height, noise, |p, part| {
        let state = if matches!(part, PinePart::Leaves) {
            leaves
        } else {
            log
        };
        let Some(i) = area.index(p) else {
            return Ok(false);
        };
        if !air[i] || !edit.queue_masked(p, state, Some(states[i]), None, mask.as_deref_mut())? {
            return Ok(false);
        }
        air[i] = false;
        Ok(true)
    })?;
    Ok(true)
}

#[derive(Clone, Copy)]
enum PinePart {
    Trunk = 0,
    Log = 1,
    Leaves = 2,
}

fn pine_size(noise: &mut Noise) -> (i32, i32) {
    (3 + noise.sample(2.) as i32, 8 + noise.sample(5.) as i32)
}

// Both callers walk exactly the same candidate offsets. A rejected trunk
// stops growth. Rejected crown positions do not stop later attempts.
fn visit_pine(
    base: Point,
    trunk: i32,
    height: i32,
    noise: &mut Noise,
    mut set: impl FnMut(Point, PinePart) -> Result<bool>,
) -> Result<()> {
    for i in 0..trunk {
        if !set(base + Point::UP * i, PinePart::Trunk)? {
            return Ok(());
        }
    }
    let center = base + Point::UP * trunk;
    for i in 0..height {
        let at = center + Point::UP * i;
        set(at, PinePart::Log)?;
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
                set(at + Point::new(x, 0, z), PinePart::Leaves)?;
            }
        }
        if !end {
            for axis in [Point::EAST, Point::SOUTH] {
                let along = Point::new(axis.z, 0, axis.x);
                for side in [-2, 2] {
                    for j in -2..=2 {
                        if noise.sample(1.) <= 0.6 {
                            set(at + axis * side + along * j, PinePart::Leaves)?;
                        }
                    }
                }
            }
        }
    }
    set(center + Point::UP * height, PinePart::Leaves)?;
    Ok(())
}

// Four trunk blocks, twelve 3x3 layers, up to ten outer rings and a cap.
// Keep repeated corners in source order for masks and history.
const MAX_PINE: usize = 4 + 12 * 9 + 10 * 20 + 1;

#[fabric::java_export(
    class = "dev.rustfabric.worldedit.GenerationRows",
    name = "pine",
    abi = "panama"
)]
fn pine_plan(rows: &mut [i32]) -> i32 {
    if rows.len() != MAX_PINE * 4 {
        return -1;
    }
    let mut noise = Noise::new();
    let (trunk, height) = pine_size(&mut noise);
    let mut output = rows.as_chunks_mut::<4>().0.iter_mut();
    let result = visit_pine(Point::ZERO, trunk, height, &mut noise, |point, part| {
        let row = output
            .next()
            .ok_or_else(|| Error::message("Pine plan exceeded its bound."))?;
        *row = [point.x, point.y, point.z, part as i32];
        Ok(true)
    });
    if result.is_err() {
        return -1;
    }
    (MAX_PINE - output.len()) as i32
}

/// Resolve random trees from this level's registry once per operation.
pub(in crate::command) struct Trees<'a> {
    key: &'a str,
    choices: Vec<&'a str>,
}
impl<'a> Trees<'a> {
    pub(in crate::command) fn new(key: &'a str, keys: &'a str) -> Self {
        let choices = if key == RANDOM {
            keys.lines().filter(|name| *name != RANDOM).collect()
        } else {
            Vec::new()
        };
        Self { key, choices }
    }

    pub(in crate::command) fn generate(
        &self,
        edit: &mut EditSession,
        point: Point,
        pos: Position,
        noise: &mut Noise,
        mask: Option<&mut Mask>,
    ) -> Result<bool> {
        let key = if self.key == RANDOM {
            self.choices[noise.sample(self.choices.len() as f64) as usize]
        } else {
            self.key
        };
        let base = point + Point::UP;
        if key == PINE {
            pine(edit, base, pos, noise, mask)
        } else {
            place_masked(Kind::Tree, edit, base, key, mask)
        }
    }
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
    let trees = Trees::new(key, keys);
    let mut count = 0;
    let mut noise = Noise::new();
    let pos = call.pos;
    call.edit(|edit| {
        visit(area, &ground, |point, _, _| {
            if !region.covers_column(point) || noise.sample(100.) > density {
                return Ok(false);
            }
            let success = trees.generate(edit, point, pos, &mut noise, None)?;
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
        span(&count.to_string(), PRIMARY),
        span(" trees created.", PRIMARY),
    ])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pine_callbacks_preserve_trunk_abort_and_crown_order() {
        let mut noise = Noise::seeded(17);
        let mut visits = Vec::new();
        visit_pine(Point::ZERO, 4, 12, &mut noise, |p, _| {
            visits.push(p);
            Ok(p.y == 0)
        })
        .unwrap();
        assert_eq!(visits, [Point::ZERO, Point::UP]);
        let mut rows = [0; MAX_PINE * 4];
        assert_eq!(pine_plan(&mut rows[1..]), -1);
        let count = pine_plan(&mut rows);
        assert!((12..=MAX_PINE as i32).contains(&count));
        let rows = &rows.as_chunks::<4>().0[..count as usize];
        let trunk = rows.iter().take_while(|row| row[3] == 0).count();
        assert!((3..=4).contains(&trunk));
        assert_eq!(rows[trunk], [0, trunk as i32, 0, 1]);
        let [x, y, z, part] = rows[rows.len() - 1];
        assert_eq!([x, z, part], [0, 0, 2]);
        assert!((8..=12).contains(&(y - trunk as i32)));
    }

    #[test]
    fn tree_registry_keeps_custom_namespaces() {
        let keys = "minecraft:oak\nworldedit:pine\n";
        assert_eq!(lookup(keys, "oak"), Some("minecraft:oak"));
        assert_eq!(lookup(keys, "minecraft:oak"), Some("minecraft:oak"));
        assert_eq!(lookup(keys, "pine"), None);
        assert_eq!(lookup(keys, "worldedit:pine"), Some(PINE));
    }
}
