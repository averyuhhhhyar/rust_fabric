// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! GravityBrush compacts each column in ascending Y order. Preserve full
//! source blocks, then clear only those sources never reused as destinations.
use super::{Call, Mask, Point, Result};
use crate::{extent::clipboard::BlockArrayClipboard, regions::CuboidRegion};
use std::collections::{HashMap, hash_map::Entry};

fn horizontal(radius: f64) -> (i32, i32) {
    let first = (-radius).floor() as i32;
    // Upstream steps a double coordinate by one and floors each sample.
    let last = first.saturating_add((radius * 2.).floor() as i32);
    (first, last)
}

fn moves(
    occupied: &[usize],
    mut emit: impl FnMut(usize, Option<usize>) -> Result<()>,
) -> Result<()> {
    for (dest, &source) in occupied.iter().enumerate() {
        if dest != source {
            emit(dest, Some(source))?;
        }
    }
    for &source in occupied {
        if source >= occupied.len() {
            emit(source, None)?;
        }
    }
    Ok(())
}

pub(super) fn run(
    call: &mut Call,
    center: Point,
    radius: f64,
    height: i32,
    mask: &mut Option<Mask>,
) -> Result<()> {
    if radius < 0. || height < 0 {
        return Ok(());
    }
    let (lo, hi) = horizontal(radius);
    let bounds = CuboidRegion::new(
        center + Point::new(lo, -height, lo),
        center + Point::new(hi, height, hi),
    )
    .bounded(call.pos);
    let data = BlockArrayClipboard::capture(call.source, bounds, center)?;
    let air = call.block("air")?;
    let mut occupied = HashMap::new();
    for &state in &data.states {
        if let Entry::Vacant(entry) = occupied.entry(state) {
            entry.insert(!call.state.blocks.info(call.source, state)?.traits.air);
        }
    }
    let size = bounds.size();
    let stride = (size.x * size.z) as usize;
    let mut column = Vec::with_capacity(size.y as usize);
    call.edit(|session| {
        for x in 0..size.x {
            for z in 0..size.z {
                let index = |y: usize| (z * size.x + x) as usize + y * stride;
                column.clear();
                column.extend((0..size.y as usize).filter(|&y| occupied[&data.states[index(y)]]));
                moves(&column, |y, source| {
                    let before = data.states[index(y)];
                    if let Some(mask) = mask {
                        let (source, blocks) = session.registry();
                        if !mask.test(blocks, source, before)? {
                            return Ok(());
                        }
                    }
                    let dest = bounds.min() + Point::new(x, y as i32, z);
                    match source.map(index) {
                        Some(row) => session.set_full(
                            dest,
                            data.states[row],
                            Some(before),
                            data.entities.get(&row),
                        ),
                        None => session.set_known(dest, air, Some(before)),
                    }
                })?;
            }
        }
        Ok(())
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fractional_radius_steps_from_the_negative_face() {
        assert_eq!(horizontal(1.25), (-2, 0));
        assert_eq!(horizontal(1.5), (-2, 1));
        assert_eq!(horizontal(2.), (-2, 2));
    }
    #[test]
    fn reused_sources_are_not_cleared_after_later_moves() {
        let mut writes = Vec::new();
        moves(&[0, 2, 3, 6], |y, source| {
            writes.push((y, source));
            Ok(())
        })
        .unwrap();
        assert_eq!(
            writes,
            [(1, Some(2)), (2, Some(3)), (3, Some(6)), (6, None)]
        );
    }
}
