// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! EditSession.drainArea and fixLiquid. Resolve states on first use and
//! traverse an immutable block snapshot while edits go through normal history.
use super::{Arguments, Call, arguments::double};
use crate::{
    Error, Result, edit_session,
    extent::clipboard::BlockArrayClipboard,
    function::{BlockInfo, split_state},
    math::BlockVector3 as Point,
    regions::CuboidRegion,
};
use fabric::server::blocks::StateId;
use std::collections::{BTreeMap, HashMap, VecDeque};

#[derive(Clone, Copy)]
enum Action {
    Drain { waterlogged: bool },
    Fix(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Visit {
    Skip,
    Spread(StateId),
    Root(StateId),
}

impl Action {
    fn drain(self) -> bool {
        matches!(self, Self::Drain { .. })
    }

    fn classify(
        self,
        block: &BlockInfo,
        output: StateId,
        mut resolve: impl FnMut(&str) -> Result<StateId>,
    ) -> Result<Visit> {
        let (kind, properties) = split_state(&block.name);
        Ok(match self {
            Self::Fix(fluid) if kind == fluid => Visit::Root(output),
            Self::Fix(_) if block.traits.air => Visit::Spread(output),
            Self::Drain { .. } if matches!(kind, "minecraft:water" | "minecraft:lava") => {
                Visit::Root(output)
            }
            Self::Drain { waterlogged: true }
                if properties.split(',').any(|v| v == "waterlogged=true") =>
            {
                let dry = block
                    .name
                    .replacen("waterlogged=true", "waterlogged=false", 1);
                Visit::Root(resolve(&dry)?)
            }
            _ => Visit::Skip,
        })
    }
}

pub(super) fn run(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let action = match call.literal {
        "fixlava" => Action::Fix("minecraft:lava"),
        "fixwater" => Action::Fix("minecraft:water"),
        _ => Action::Drain {
            waterlogged: args.flag('w'),
        },
    };
    let radius = double(args.required("<radius>")?, "<radius>", "any double")?.max(0.);
    args.finish()?;
    call.check_radius(radius)?;
    let origin = call.origin()?;
    if !origin.in_world(call.pos) {
        return Err(Error::message("Outside the world."));
    }
    // fixLiquid starts from the whole 3³ neighborhood even at radius 0.
    let size = ((radius + 0.5).floor() as i32).max(1);
    let low = Point::new(size, size, size);
    let high = Point::new(size, if action.drain() { size } else { 1 }, size);
    let region = CuboidRegion::new(origin - low, origin + high).bounded(call.pos);
    let (states, entities) = match action {
        Action::Drain { waterlogged: true } => {
            // Preserve inventories and custom data when draining a container.
            let old = BlockArrayClipboard::capture(call.source, region, origin)?;
            (old.states, old.entities)
        }
        _ => (edit_session::read(call.source, region)?, BTreeMap::new()),
    };
    let output = call.block(match action {
        Action::Drain { .. } => "minecraft:air",
        Action::Fix(name) => name,
    })?;

    let mut palette = HashMap::new();
    for &state in &states {
        if let std::collections::hash_map::Entry::Vacant(entry) = palette.entry(state) {
            let block = call.state.blocks.info(call.source, state)?;
            entry.insert(action.classify(block, output, |dry| {
                call.source
                    .block_state(dry)?
                    .ok_or_else(|| Error::message("Unknown block state."))
            })?);
        }
    }
    let count = call.edit(|edit| {
        traverse(
            region,
            origin,
            radius,
            action.drain(),
            |index| palette[&states[index]],
            |point, index, target| {
                edit.set_full(point, target, Some(states[index]), entities.get(&index))
            },
        )
    })?;
    let verb = if action.drain() { "drained" } else { "fixed" };
    call.info(format!("{count} blocks have been {verb}."))
}

fn traverse(
    region: CuboidRegion,
    origin: Point,
    radius: f64,
    drain: bool,
    cell: impl Fn(usize) -> Visit,
    mut place: impl FnMut(Point, usize, StateId) -> Result<()>,
) -> Result<()> {
    let mut seen = vec![false; region.checked_len()?];
    let mut queue = VecDeque::new();
    let inside = |point: Point| {
        let d = point - origin;
        let square = |coord: i32| (f64::from(coord) / (radius + 0.5)).powi(2);
        (drain || point.y <= origin.y) && square(d.x) + square(d.y) + square(d.z) <= 1.
    };
    let one = Point::new(1, 1, 1);
    for point in CuboidRegion::new(origin - one, origin + one).points() {
        if let Some(index) = region.index(point)
            && (!drain || inside(point))
            && let Visit::Root(output) = cell(index)
        {
            seen[index] = true;
            queue.push_back((point, index, output));
        }
    }
    while let Some((point, index, output)) = queue.pop_front() {
        place(point, index, output)?;
        let [east, west, south, north, down, up] = point.neighbors();
        let adjacent = if drain {
            [down, up, west, east, north, south]
        } else {
            [east, west, south, north, down, up]
        };
        for next in adjacent.into_iter().take(if drain { 6 } else { 5 }) {
            let Some(i) = region.index(next) else {
                continue;
            };
            if std::mem::replace(&mut seen[i], true) || !inside(next) {
                continue;
            }
            if let Visit::Root(target) | Visit::Spread(target) = cell(i) {
                queue.push_back((next, i, target));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    fn points(drain: bool, radius: f64, roots: &[Point], open: bool) -> HashSet<Point> {
        let region = CuboidRegion::new(Point::new(-3, -3, -3), Point::new(3, 3, 3));
        let mut result = HashSet::new();
        let id = StateId::from_raw(1).unwrap();
        let mut cells =
            vec![if open { Visit::Spread(id) } else { Visit::Skip }; region.checked_len().unwrap()];
        for &point in roots {
            cells[region.index(point).unwrap()] = Visit::Root(id);
        }
        traverse(
            region,
            Point::ZERO,
            radius,
            drain,
            |i| cells[i],
            |p, _, _| {
                assert!(result.insert(p));
                Ok(())
            },
        )
        .unwrap();
        result
    }

    #[test]
    fn draining_clips_roots_and_requires_connected_liquids() {
        let east = Point::EAST;
        let y = Point::UP;
        let roots = [Point::ZERO, east, y, y * 2, east * 3];
        assert_eq!(
            points(true, 0., &roots, false),
            HashSet::from([Point::ZERO])
        );
        assert_eq!(
            points(true, 3., &roots, false),
            HashSet::from([Point::ZERO, east, y, y * 2])
        );
    }

    #[test]
    fn fixing_seeds_above_the_origin_but_never_spreads_upward() {
        assert!(points(false, 2., &[], true).is_empty());
        let high = Point::UP;
        let touched = points(false, 0., &[high], true);
        assert_eq!(touched, HashSet::from([high, Point::ZERO]));
        let lower = points(false, 1., &[-high], true);
        assert!(lower.iter().all(|p| p.y == -1));
        assert_eq!(lower.len(), 5);
    }
}
