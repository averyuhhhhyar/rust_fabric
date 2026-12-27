// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! UtilityCommands and the DownwardVisitor/RecursiveVisitor traversal.
use super::{Arguments, Call, arguments::double};
use crate::{Error, Result, edit_session, math::BlockVector3 as Point, regions::CuboidRegion};
use std::collections::VecDeque;

pub(super) fn fill(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let mut pattern = call.pattern(args)?;
    let radius = double(args.required("<radius>")?, "<radius>", "any double")?.max(1.);
    let recursive = call.literal == "/fillr";
    let depth = args
        .integer("[depth]", if recursive { i32::MAX } else { 1 })?
        .max(1);
    args.finish()?;
    call.check_radius(radius)?;
    let origin = call.origin()?;
    if !origin.in_world(call.pos) {
        return Err(Error::message("Outside the world."));
    }
    let size = (radius + 0.5).floor() as i32;
    let lower = size.min(
        origin
            .y
            .saturating_sub(floor(origin.y, depth, call.pos.min_y)),
    );
    let region = CuboidRegion::new(
        origin - Point::new(size, lower, size),
        origin + Point::new(size, 0, size),
    );
    let states = edit_session::read(call.source, region)?;
    let mut air = Vec::with_capacity(states.len());
    for state in &states {
        air.push(call.state.blocks.info(call.source, *state)?.traits.air);
    }
    let count = call.edit(|edit| {
        flood(region, origin, radius, recursive, &mut air, |p, index| {
            edit.set_pattern(p, &mut pattern, Some(states[index]))
        })
    })?;
    call.info(format!("{count} blocks have been filled."))
}

/// RecursiveVisitor uses the default breadth-first axes. DownwardVisitor
/// and NonRisingVisitor replace them with a horizontal-first list.
pub(super) fn adjacent(point: Point, recursive: bool) -> impl Iterator<Item = Point> {
    let [east, west, south, north, down, up] = point.neighbors();
    let ordered = if recursive {
        [down, up, west, east, north, south]
    } else {
        [east, west, south, north, down, up]
    };
    ordered.into_iter().take(if recursive { 6 } else { 5 })
}

/// Share the command's exact visit order with mutable JVM direction lists.
/// Emit both lists once per class loader, with no native call per callback.
#[fabric::java_export(class = "dev.rustfabric.worldedit.FloodTraversal", abi = "panama")]
fn axes(directions: &mut [i32]) -> bool {
    if directions.len() != 33 {
        return false;
    }
    for (out, point) in directions
        .as_chunks_mut::<3>()
        .0
        .iter_mut()
        .zip(adjacent(Point::ZERO, true).chain(adjacent(Point::ZERO, false)))
    {
        *out = [point.x, point.y, point.z];
    }
    true
}

/// Depth includes the starting layer. Clamp before subtracting a possibly
/// maximal depth at a negative world height.
#[fabric::java_export(class = "dev.rustfabric.worldedit.FloodTraversal", abi = "panama")]
fn floor(y: i32, depth: i32, min_y: i32) -> i32 {
    y.saturating_sub(depth.saturating_sub(1)).max(min_y)
}

fn flood(
    region: CuboidRegion,
    origin: Point,
    radius: f64,
    recursive: bool,
    air: &mut [bool],
    mut place: impl FnMut(Point, usize) -> Result<()>,
) -> Result<()> {
    let first = region
        .index(origin)
        .ok_or_else(|| Error::message("Outside the world."))?;
    let mut pending = VecDeque::from([(origin, first)]);
    // BreadthFirstSearch.visit(origin) enqueues even a solid origin.
    air[first] = false;
    let radius = radius + 0.5;
    let squared = |n: i32| (f64::from(n) / radius).powi(2);
    while let Some((p, index)) = pending.pop_front() {
        place(p, index)?;
        for q in adjacent(p, recursive) {
            let Some(i) = region.index(q) else { continue };
            // The reference marks a candidate visited before checking direction.
            if !std::mem::take(&mut air[i]) {
                continue;
            }
            if !recursive && p.y != origin.y && q.y >= p.y {
                continue;
            }
            let diff = q - origin;
            if squared(diff.x) + squared(diff.y) + squared(diff.z) <= 1. {
                pending.push_back((q, i));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_position_is_always_visited_and_the_radius_is_inclusive() {
        let origin = Point::ZERO;
        let r = CuboidRegion::new(Point::new(-3, 0, -3), Point::new(3, 0, 3));
        for (air, expected) in [(true, 37), (false, 1)] {
            let mut cells = vec![air; r.checked_len().unwrap()];
            let mut count = 0;
            flood(r, origin, 3., false, &mut cells, |_, _| {
                count += 1;
                Ok(())
            })
            .unwrap();
            assert_eq!(count, expected);
        }
    }

    #[test]
    fn axes_and_floor_share_command_boundaries() {
        let mut output = [42; 33];
        assert!(!axes(&mut output[1..]));
        assert_eq!(output, [42; 33]);
        assert!(axes(&mut output));
        assert_eq!(&output[..6], &[0, -1, 0, 0, 1, 0]);
        assert_eq!(
            &output[18..],
            &[1, 0, 0, -1, 0, 0, 0, 0, 1, 0, 0, -1, 0, -1, 0]
        );
        assert_eq!(floor(-64, i32::MAX, i32::MIN), i32::MIN);
        assert_eq!(floor(-3, 3, -64), -5);
        assert_eq!(floor(200, i32::MAX, -64), -64);
        assert_eq!(floor(-56, 1, -64), -56);
    }

    #[test]
    fn fill_order_is_observable_at_the_first_limited_write() {
        let region = CuboidRegion::new(Point::new(-1, -1, -1), Point::new(1, 0, 1));
        for (recursive, expected) in [
            (
                true,
                [
                    -Point::UP,
                    -Point::EAST,
                    Point::EAST,
                    -Point::SOUTH,
                    Point::SOUTH,
                ],
            ),
            (
                false,
                [
                    Point::EAST,
                    -Point::EAST,
                    Point::SOUTH,
                    -Point::SOUTH,
                    -Point::UP,
                ],
            ),
        ] {
            let mut order = Vec::new();
            let mut air = [true; 18];
            flood(region, Point::ZERO, 1., recursive, &mut air, |point, _| {
                order.push(point);
                Ok(())
            })
            .unwrap();
            assert_eq!(order[0], Point::ZERO);
            assert_eq!(&order[1..6], &expected);
        }
    }

    #[test]
    fn recursive_fill_reaches_below_an_overhang() {
        let r = CuboidRegion::new(Point::new(0, -1, 0), Point::new(1, 0, 0));
        let mut downward = [true, true, true, false];
        let mut recursive = downward;
        let count = |cells: &mut [bool], recurse| {
            let mut n = 0;
            flood(r, Point::ZERO, 2., recurse, cells, |_, _| {
                n += 1;
                Ok(())
            })
            .unwrap();
            n
        };
        assert_eq!(count(&mut downward, false), 2);
        assert_eq!(count(&mut recursive, true), 3);
    }
}
