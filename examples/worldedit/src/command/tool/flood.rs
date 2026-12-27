// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! FloodFillTool follows face-connected blocks of the initial type. Use
//! an explicit stack so a long connected component cannot overflow JNI's
//! server thread stack. Preserve recursive encounter order under //limit.
use super::{Call, Point, Result};
use crate::{
    Error, edit_session,
    function::{Pattern, split_state},
    regions::CuboidRegion,
};

// The first matching step must go east. RecursiveVisitor uses different axes.
fn steps() -> [Point; 6] {
    [
        Point::EAST,
        -Point::EAST,
        Point::SOUTH,
        -Point::SOUTH,
        Point::UP,
        -Point::UP,
    ]
}

fn cube(radius: f64) -> Option<CuboidRegion> {
    // Check before narrowing. RecursivePickaxe compares squared distances.
    if !radius.is_finite() || radius.abs() > 2048.0 {
        return None;
    }
    let r = radius.abs() as i32;
    let extent = Point::new(r, r, r);
    let bounds = CuboidRegion::new(-extent, extent);
    bounds.checked_len().ok().map(|_| bounds)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.MiningPlan", abi = "panama")]
fn width(radius: f64) -> i32 {
    cube(radius).map_or(0, |bounds| bounds.size().x)
}

/// Plugin callbacks may change the next block. Export only geometry in one
/// transfer. Bit 6 marks an unvisited cell and bits 0..5 are outgoing edges
/// in depth-first order. The caller consumes those bits while invoking edits.
#[fabric::java_export(class = "dev.rustfabric.worldedit.MiningPlan", abi = "panama")]
fn graph(radius: f64, edges: &mut [u8], offsets: &mut [i32]) -> bool {
    let Some(bounds) = cube(radius) else {
        return false;
    };
    if edges.len() != bounds.volume() as usize || offsets.len() != 6 {
        return false;
    }
    let side = bounds.size().x;
    for (slot, step) in offsets.iter_mut().zip(steps()) {
        *slot = (step.y * side + step.z) * side + step.x;
    }
    let limit = radius.powi(2);
    for (index, cell) in edges.iter_mut().enumerate() {
        let at = bounds.point_at(index);
        *cell = 0;
        if at.squared_length() <= limit {
            *cell = 64;
            for (bit, step) in steps().into_iter().enumerate() {
                if (at + step).squared_length() <= limit {
                    *cell |= 1 << bit;
                }
            }
        }
    }
    true
}

pub(super) fn visit(
    origin: Point,
    radius: f64,
    bounds: CuboidRegion,
    mut apply: impl FnMut(Point, usize) -> Result<bool>,
) -> Result<()> {
    let mut seen = vec![false; bounds.checked_len()?];
    let mut stack = vec![origin];
    let limit = radius.powi(2);
    while let Some(p) = stack.pop() {
        let Some(index) = bounds.index(p) else {
            continue;
        };
        if std::mem::replace(&mut seen[index], true) || (p - origin).squared_length() > limit {
            continue;
        }
        if apply(p, index)? {
            // Opposite order on a stack so that +X is visited first.
            stack.extend(steps().into_iter().rev().map(|step| p + step));
        }
    }
    Ok(())
}

pub(super) fn apply(
    call: &mut Call,
    origin: Point,
    radius: i32,
    pattern: &mut Pattern,
) -> Result<()> {
    if radius < 0 {
        return Ok(());
    }
    // Reject oversized configured radii before adding world coordinates.
    if radius > 2048 {
        return Err(Error::message("Too many blocks in the operation."));
    }
    let reach = Point::new(radius, radius, radius);
    let bounds = CuboidRegion::new(origin - reach, origin + reach).bounded(call.pos);
    let cells = edit_session::read(call.source, bounds)?;
    let Some(center) = bounds.index(origin) else {
        return Ok(());
    };
    let initial = call.state.blocks.info(call.source, cells[center])?;
    if initial.traits.air {
        return Ok(());
    }
    let id = split_state(&initial.name).0.to_owned();
    if id == "minecraft:bedrock" && !call.source.has_permission("worldedit:override.bedrock")? {
        return Ok(());
    }
    match call.edit(|edit| {
        visit(origin, radius.into(), bounds, |p, index| {
            let state = cells[index];
            if state != cells[center] {
                let (source, blocks) = edit.registry();
                if split_state(&blocks.info(source, state)?.name).0 != id {
                    return Ok(false);
                }
            }
            edit.set_pattern(p, pattern, Some(state))?;
            Ok(true)
        })
    }) {
        Ok(_) => Ok(()),
        Err(Error::ChangeLimit(_)) => Err(Error::message("Max blocks change limit reached.")),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radial_boundary_and_depth_first_order_match_the_recursive_walk() {
        let p = Point::new(-24, 10, 37);
        let extent = Point::new(2, 2, 2);
        let bounds = CuboidRegion::new(p - extent, p + extent);
        let mut visits = Vec::new();
        visit(p, 1., bounds, |at, _| {
            visits.push(at - p);
            Ok(true)
        })
        .unwrap();
        assert_eq!(
            visits,
            [
                Point::ZERO,
                Point::EAST,
                -Point::EAST,
                Point::SOUTH,
                -Point::SOUTH,
                Point::UP,
                -Point::UP
            ]
        );
        visits.clear();
        visit(p, 2., bounds, |at, _| {
            visits.push(at - p);
            Ok(at != p + Point::EAST)
        })
        .unwrap();
        assert_eq!(visits.len(), 32);
        assert!(!visits.contains(&Point::new(2, 0, 0)));
    }

    #[test]
    fn exported_steps_match_native_visit_with_a_blocked_branch() {
        for radius in [0.0, 1.0, -1.5, 2.0, 4.25] {
            let bounds = cube(radius).unwrap();
            let mut edges = vec![255; bounds.checked_len().unwrap()];
            let mut offsets = [0; 6];
            assert!(graph(radius, &mut edges, &mut offsets));
            let mut expected = Vec::new();
            visit(Point::ZERO, radius, bounds, |pos, index| {
                expected.push(index);
                Ok(pos != Point::EAST)
            })
            .unwrap();
            let mut pending = vec![edges.len() / 2];
            let mut order = Vec::new();
            while let Some(index) = pending.pop() {
                let cell = std::mem::take(&mut edges[index]);
                if cell == 0 {
                    continue;
                }
                assert_ne!(cell & 64, 0);
                order.push(index);
                if bounds.point_at(index) != Point::EAST {
                    for (bit, delta) in offsets.iter().enumerate().rev() {
                        if cell & (1 << bit) != 0 {
                            pending.push((index as i32 + delta) as usize);
                        }
                    }
                }
            }
            assert_eq!(order, expected);
        }
    }

    #[test]
    fn invalid_mining_plan_does_not_change_either_output() {
        assert_eq!(width(127.99), 255);
        let mut edges = [255; 27];
        let mut offsets = [42; 6];
        for radius in [128., f64::NEG_INFINITY, f64::NAN, f64::MAX] {
            assert_eq!(width(radius), 0);
            assert!(!graph(radius, &mut edges, &mut offsets));
        }
        assert!(!graph(1., &mut edges[..26], &mut offsets));
        assert!(!graph(1., &mut edges, &mut offsets[..5]));
        assert_eq!(edges, [255; 27]);
        assert_eq!(offsets, [42; 6]);
    }
}
