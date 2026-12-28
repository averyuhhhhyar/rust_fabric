// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! LayerVisitor, GroundFunction and Naturalizer. Inspect each column from
//! top to bottom, including the cell immediately above the selection.

pub(super) mod forest;
pub(super) mod pumpkins;
use super::{Arguments, Call};
use crate::{
    Result, edit_session,
    function::{Noise, Pattern, split_state},
    math::BlockVector3 as Point,
    regions::CuboidRegion,
};
use fabric::server::blocks::StateId;
use std::collections::HashMap;

const SOIL: [&str; 3] = ["minecraft:grass_block", "minecraft:dirt", "minecraft:stone"];

enum Layers {
    Overlay(Pattern),
    Naturalize([StateId; 3]),
}

impl Layers {
    fn ground(&self, call: &mut Call, state: StateId) -> Result<bool> {
        let info = call.state.blocks.info(call.source, state)?;
        Ok(match self {
            Self::Overlay(_) => !info.traits.air,
            Self::Naturalize(_) => SOIL.contains(&split_state(&info.name).0),
        })
    }
}

pub(super) fn run(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let mut action = if call.literal == "/overlay" {
        Layers::Overlay(call.pattern(args)?)
    } else {
        Layers::Naturalize([
            call.block(SOIL[0])?,
            call.block(SOIL[1])?,
            call.block(SOIL[2])?,
        ])
    };
    args.finish()?;
    let selection = call.selection()?;
    let region = selection.bounds.bounded(call.pos);
    let scan = CuboidRegion::new(region.min(), region.max() + Point::UP).bounded(call.pos);
    let states = edit_session::read(call.source, scan)?;
    let mut types = HashMap::new();
    let mut ground = Vec::with_capacity(states.len());
    for &state in &states {
        let accepted = match types.entry(state) {
            std::collections::hash_map::Entry::Occupied(entry) => *entry.get(),
            std::collections::hash_map::Entry::Vacant(entry) => {
                *entry.insert(action.ground(call, state)?)
            }
        };
        ground.push(accepted);
    }

    let affected = call.edit(|edit| {
        visit(region, &ground, |at, index, depth| {
            if !selection.covers_column(at) {
                return Ok(false);
            }
            match &mut action {
                Layers::Overlay(pattern) => {
                    let above = at + Point::UP;
                    let previous = scan.index(above).map(|i| states[i]);
                    edit.set_pattern(above, pattern, previous)?;
                    Ok(false)
                }
                Layers::Naturalize(soil) => {
                    let target = soil[soil_layer(depth)];
                    if states[index] != target {
                        edit.set_known(at, target, Some(states[index]))?;
                    }
                    Ok(true)
                }
            }
        })
    })?;
    match action {
        Layers::Overlay(_) => call.info(format!("{affected} blocks have been overlaid.")),
        Layers::Naturalize(_) => call.info(format!(
            "{affected} block(s) have been made to look more natural."
        )),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Terrain {
    Air,
    Grass,
    Sand,
    Other,
}

fn terrain(name: &str, air: bool) -> Terrain {
    if air {
        return Terrain::Air;
    }
    match split_state(name).0 {
        "minecraft:grass_block" => Terrain::Grass,
        "minecraft:sand" => Terrain::Sand,
        _ => Terrain::Other,
    }
}

fn classify(call: &mut Call, states: &[StateId]) -> Result<HashMap<StateId, Terrain>> {
    let mut types = HashMap::new();
    for &state in states {
        if let std::collections::hash_map::Entry::Vacant(entry) = types.entry(state) {
            let info = call.state.blocks.info(call.source, state)?;
            entry.insert(terrain(&info.name, info.traits.air));
        }
    }
    Ok(types)
}

pub(super) fn flora(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let density = super::arguments::double(args.next().unwrap_or("5"), "[density]", "any double")?;
    args.finish()?;
    let selection = call.selection()?;
    if !(0.0..=100.0).contains(&density) {
        return Err(crate::Error::message("Density must be in [0, 100]"));
    }
    let mut affected = 0usize;
    if density > 0.0 {
        let region = selection.bounds.bounded(call.pos);
        let scan = CuboidRegion::new(region.min(), region.max() + Point::UP).bounded(call.pos);
        let states = edit_session::read(call.source, scan)?;
        let terrain = classify(call, &states)?;
        let ground = states
            .iter()
            .map(|id| terrain[id] != Terrain::Air)
            .collect::<Vec<_>>();
        let mut temperate = Pattern::flora(
            &mut call.state.blocks,
            call.source,
            "300%short_grass,5%poppy,5%dandelion",
        )?;
        let mut desert = Pattern::flora(
            &mut call.state.blocks,
            call.source,
            "30%dead_bush,20%cactus,300%air",
        )?;
        let mut noise = Noise::new();
        call.edit(|edit| {
            visit(region, &ground, |at, index, _| {
                if !selection.covers_column(at) || noise.sample(100.) > density {
                    return Ok(false);
                }
                let pattern = match terrain[&states[index]] {
                    Terrain::Grass => &mut temperate,
                    Terrain::Sand => &mut desert,
                    _ => return Ok(false),
                };
                let (source, blocks) = edit.registry();
                let plant = pattern
                    .sample_at(at, source, blocks, Some(states[index]))?
                    .state;
                let above = at + Point::UP;
                edit.set_known(above, plant, scan.index(above).map(|i| states[i]))?;
                // GroundFunction counts successful applications, including air
                // chosen by the desert pattern and writes skipped by a mask.
                affected += 1;
                Ok(false)
            })
        })?;
    }
    call.source.reply_styled(&[
        super::feedback::span(&affected.to_string(), super::feedback::PRIMARY),
        super::feedback::span(" flora created.", super::feedback::PRIMARY),
    ])?;
    Ok(())
}

const fn soil_layer(depth: i32) -> usize {
    match depth {
        0 => 0,
        1..=3 => 1,
        _ => 2,
    }
}

/// Resolve the finite surface prefix once for the JVM adapter. The last
/// entry applies below the prefix and to custom negative depth arguments.
#[fabric::java_export(class = "dev.rustfabric.worldedit.SoilLayers", abi = "panama")]
fn profile(layers: &mut [i32]) -> bool {
    let [top, one, two, three, other] = layers else {
        return false;
    };
    for (cell, depth) in [(top, 0), (one, 1), (two, 2), (three, 3), (other, 4)] {
        *cell = soil_layer(depth) as i32;
    }
    true
}

#[cfg(test)]
mod profile_tests {
    use super::*;

    #[test]
    fn soil_palette_matches_native_edits() {
        let mut layers = [-1; 5];
        assert!(!profile(&mut layers[..4]));
        assert_eq!(layers, [-1; 5]);
        assert!(profile(&mut layers));
        assert_eq!(layers, [0, 1, 1, 1, 2]);
        for depth in [i32::MIN, -1, 0, 1, 2, 3, 4, i32::MAX] {
            let index = (depth as usize).min(layers.len() - 1);
            assert_eq!(soil_layer(depth), layers[index] as usize);
        }
    }
}

pub(super) fn visit(
    region: CuboidRegion,
    ground: &[bool],
    mut apply: impl FnMut(Point, usize, i32) -> Result<bool>,
) -> Result<()> {
    let (lo, hi) = (region.min(), region.max());
    let size = region.size();
    let stride = size.x as usize * size.z as usize;
    let above = stride * size.y as usize;
    for z in lo.z..=hi.z {
        for x in lo.x..=hi.x {
            let column = (z - lo.z) as usize * size.x as usize + (x - lo.x) as usize;
            if ground.get(above + column) == Some(&true) {
                continue;
            }
            let mut surface = None;
            for y in (lo.y..=hi.y).rev() {
                let index = column + stride * (y - lo.y) as usize;
                if ground[index] {
                    // Count depth through caves and ineligible materials.
                    let top = *surface.get_or_insert(y);
                    if !apply(Point::new(x, y, z), index, top - y)? {
                        break;
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flora_does_not_plant_on_other_non_air_materials() {
        assert_eq!(
            terrain("minecraft:grass_block[snowy=true]", false),
            Terrain::Grass
        );
        assert_eq!(terrain("minecraft:sand", false), Terrain::Sand);
        for name in ["minecraft:dirt", "minecraft:red_sand", "minecraft:water"] {
            assert_eq!(terrain(name, false), Terrain::Other);
        }
        assert_eq!(terrain("minecraft:cave_air", true), Terrain::Air);
    }

    #[test]
    fn above_ground_blocks_hide_columns_and_gaps_still_count_toward_depth() {
        let region = CuboidRegion::new(Point::new(-1, 1, 5), Point::new(1, 5, 5));
        let mut ground = [true; 18];
        // The middle column is hidden. Left surface has a two-cell cave.
        ground[15..].copy_from_slice(&[false, true, false]);
        ground[9] = false;
        ground[6] = false;
        let mut visited = Vec::new();
        visit(region, &ground, |p, index, depth| {
            assert_eq!(region.index(p), Some(index));
            visited.push((p.x, p.y, soil_layer(depth)));
            Ok(true)
        })
        .unwrap();
        assert_eq!(
            visited,
            [
                (-1, 5, 0),
                (-1, 2, 1),
                (-1, 1, 2),
                (1, 5, 0),
                (1, 4, 1),
                (1, 3, 1),
                (1, 2, 1),
                (1, 1, 2)
            ]
        );
    }

    #[test]
    fn overlay_stops_at_first_hit_and_handles_world_height_limit() {
        let region = CuboidRegion::new(Point::ZERO, Point::new(1, 2, 0));
        let mut positions = Vec::new();
        visit(
            region,
            &[true, true, true, true, false, true],
            |p, _, depth| {
                positions.push(p);
                assert_eq!(depth, 0);
                Ok(false)
            },
        )
        .unwrap();
        assert_eq!(positions, [Point::new(0, 1, 0), Point::new(1, 2, 0)]);
    }
}
