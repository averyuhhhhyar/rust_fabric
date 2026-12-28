// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! SnowSimulator uses LayerVisitor to stop at the first solid block or
//! water. Only new snow in an air cell requires a live placement check.
use super::{
    Arguments, Call, CuboidRegion, PRIMARY, Point, Result, StateId, area, edit_session, span,
    split_state,
};
use crate::{command::layers, edit_session::EditSession, history::BATCH};
use fabric::java::{JObject, Java};
use std::collections::{HashMap, hash_map::Entry};

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.SnowPlacement",
    name = "check",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;[I)V"
)]
fn check(java: &mut Java, level: &JObject<'_>, points: &JObject<'_>) -> fabric::Result<()> {}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Block {
    Air,
    Water,
    Layers(u8),
    Solid,
    Other,
}

impl Block {
    fn parse(name: &str, air: bool, solid: bool) -> Self {
        let (kind, props) = split_state(name);
        if air {
            return Self::Air;
        }
        match kind {
            "minecraft:water" => Self::Water,
            "minecraft:snow" => Self::Layers(
                props
                    .split(',')
                    .find_map(|prop| prop.strip_prefix("layers=")?.parse().ok())
                    .unwrap_or(1),
            ),
            _ if solid => Self::Solid,
            _ => Self::Other,
        }
    }

    fn ground(self) -> bool {
        matches!(self, Self::Solid | Self::Water)
    }
}

// A layer is replaced by a full block when there is no level two
// steps above it. Java properties supply the actual set of valid levels.
fn layer_step(level: i32) -> [i32; 2] {
    [level.wrapping_add(1), level.wrapping_add(2)]
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.WeatherColumns", abi = "panama")]
fn layers(rows: &mut [i32], first: i32) -> bool {
    let (pairs, tail) = rows.as_chunks_mut::<2>();
    if !tail.is_empty() {
        return false;
    }
    for (index, row) in pairs.iter_mut().enumerate() {
        *row = layer_step(first.wrapping_add(index as i32));
    }
    true
}

struct Change {
    at: Point,
    current: StateId,
    next: StateId,
    check: bool,
}

fn apply(
    edit: &mut EditSession,
    changes: &[Change],
    mut mask: Option<&mut crate::function::Mask>,
) -> Result<()> {
    let points: Vec<_> = changes
        .iter()
        .filter(|change| change.check)
        .map(|change| [change.at.x, change.at.y, change.at.z])
        .collect();
    let mut allowed = vec![0; points.len()];
    if !points.is_empty() {
        edit.registry().0.with_level_java(|java, level| {
            let xyz = points.as_flattened();
            let work = java.env.new_int_array(xyz.len())?;
            work.set_region(java.env, 0, xyz)?;
            check(java, level, &work)?;
            work.get_region(java.env, 0, &mut allowed)
        })?;
    }
    let mut decisions = allowed.into_iter();
    for change in changes {
        if !change.check || decisions.next() == Some(1) {
            edit.queue_masked(
                change.at,
                change.next,
                Some(change.current),
                None,
                mask.as_deref_mut(),
            )?;
        }
    }
    Ok(())
}

fn cylinder(origin: Point, radius: f64, height: i32) -> CuboidRegion {
    // CylinderRegion floors both coordinates independently. Its membership
    // test then uses radius + 0.5, unlike the distance test in green/thaw.
    let lo = radius.ceil() as i32;
    let hi = radius.floor() as i32;
    CuboidRegion::new(
        origin - Point::new(lo, height, lo),
        origin + Point::new(hi, height, hi),
    )
}

fn in_radius(origin: Point, point: Point, radius: f64) -> bool {
    let dx = f64::from(point.x - origin.x) / (radius + 0.5);
    let dz = f64::from(point.z - origin.z) / (radius + 0.5);
    dx * dx + dz * dz <= 1.
}

pub(in crate::command) fn run(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let (origin, radius, height) = area(call, args)?;
    let stack = args.flag('s');
    let region = cylinder(origin, radius, height).bounded(call.pos);
    let count = cover(call, region, stack, None, |point| {
        in_radius(origin, point, radius)
    })?;
    call.source.reply_styled(&[
        span(&count.to_string(), PRIMARY),
        span(" surfaces have been covered.", PRIMARY),
    ])?;
    Ok(())
}

pub(in crate::command) fn cover(
    call: &mut Call,
    region: CuboidRegion,
    stack: bool,
    mut mask: Option<&mut crate::function::Mask>,
    contains: impl Fn(Point) -> bool,
) -> Result<usize> {
    let scan = CuboidRegion::new(region.min(), region.max() + Point::UP).bounded(call.pos);
    let states = edit_session::read(call.source, scan)?;
    let mut types = HashMap::new();
    let mut ground = Vec::with_capacity(states.len());
    for &state in &states {
        let block = match types.entry(state) {
            Entry::Occupied(entry) => *entry.get(),
            Entry::Vacant(entry) => {
                let info = call.state.blocks.info(call.source, state)?;
                *entry.insert(Block::parse(
                    &info.name,
                    info.traits.air,
                    info.traits.legacy_solid,
                ))
            }
        };
        ground.push(block.ground());
    }
    let source = call.block("water")?;
    let ice = call.block("ice")?;
    let snow = call.block("snow")?;
    let mut higher = [snow; 9];
    if stack {
        for (i, state) in higher.iter_mut().enumerate().skip(1) {
            let [next, probe] = layer_step(i as i32);
            *state = if probe > 8 {
                call.block("snow_block")?
            } else {
                call.block(&format!("snow[layers={next}]"))?
            };
        }
    }
    let count = call.edit(|edit| {
        let mut batch = Vec::new();
        layers::visit(region, &ground, |point, index, _| {
            if !contains(point) {
                return Ok(false);
            }
            let current = states[index];
            if current == source {
                batch.push(Change {
                    at: point,
                    current,
                    next: ice,
                    check: false,
                });
            } else if types[&current] == Block::Solid {
                let above = point + Point::UP;
                let Some(row) = scan.index(above) else {
                    return Ok(false);
                };
                let current = states[row];
                let (next, check) = match types[&current] {
                    Block::Air => (snow, true),
                    Block::Layers(n) if stack && (1..=8).contains(&n) => {
                        (higher[usize::from(n)], false)
                    }
                    _ => return Ok(false),
                };
                batch.push(Change {
                    at: above,
                    current,
                    next,
                    check,
                });
            }
            if batch.len() == BATCH {
                apply(edit, &batch, mask.as_deref_mut())?;
                batch.clear();
            }
            Ok(false)
        })?;
        apply(edit, &batch, mask)
    })?;
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snow_steps_include_the_first_full_block_and_custom_integer_properties() {
        let mut rows = [0; 6];
        assert!(layers(&mut rows, 6));
        assert_eq!(rows, [7, 8, 8, 9, 9, 10]);
        assert!(layers(&mut rows[..2], i32::MAX));
        assert_eq!(&rows[..2], &[i32::MIN, i32::MIN + 1]);
        assert!(!layers(&mut rows[..1], 0));
    }

    #[test]
    fn fractional_cylinder_floors_both_faces_before_membership() {
        let origin = Point::new(-3, 100, -2);
        let bounds = cylinder(origin, 1.5, 1);
        assert_eq!(bounds.min(), Point::new(-5, 99, -4));
        assert_eq!(bounds.max(), Point::new(-2, 101, -1));
        assert!(in_radius(origin, origin + Point::EAST + Point::SOUTH, 1.));
        assert!(!in_radius(origin, bounds.min(), 1.5));
    }
    #[test]
    fn snow_layers_never_hide_the_support_and_flowing_water_stops_a_scan() {
        assert_eq!(
            Block::parse("minecraft:snow[layers=7]", false, true),
            Block::Layers(7)
        );
        assert!(!Block::Layers(7).ground());
        assert!(Block::parse("minecraft:water[level=3]", false, false).ground());
        assert!(!Block::parse("minecraft:air", true, false).ground());
    }
}
