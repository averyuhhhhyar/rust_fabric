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
            stack.extend([
                p - Point::UP,
                p + Point::UP,
                p - Point::SOUTH,
                p + Point::SOUTH,
                p - Point::EAST,
                p + Point::EAST,
            ]);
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
}
