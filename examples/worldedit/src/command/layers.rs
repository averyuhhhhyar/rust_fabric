// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! LayerVisitor, GroundFunction and Naturalizer. Inspect each column from
//! top to bottom, including the cell immediately above the selection.

use super::{Arguments, Call};
use crate::{
    Result, edit_session,
    function::{Pattern, split_state},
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
    let region = call.region()?.bounded(call.pos);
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
        visit(region, &ground, |at, index, depth| match &mut action {
            Layers::Overlay(pattern) => {
                let above = at + Point::UP;
                let previous = scan.index(above).map(|i| states[i]);
                edit.set_known(above, pattern.next(), previous)?;
                Ok(false)
            }
            Layers::Naturalize(soil) => {
                let target = soil[soil_layer(depth)];
                if states[index] != target {
                    edit.set_known(at, target, Some(states[index]))?;
                }
                Ok(true)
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

const fn soil_layer(depth: i32) -> usize {
    match depth {
        0 => 0,
        1..=3 => 1,
        _ => 2,
    }
}

fn visit(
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
