// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! EditSession.morph uses simultaneous passes over a sphere inside a
//! one-block border. Erosion and dilation each read the preceding pass.
mod session;
use super::{Arguments, Call, Mask, Point, Result};
use crate::{edit_session, regions::CuboidRegion};
use fabric::server::blocks::StateId;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy)]
pub(super) struct Morph {
    erode: (i32, i32),
    dilate: (i32, i32),
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
struct Cell {
    state: StateId,
    open: bool,
}

fn padded_bounds(origin: Point, radius: f64) -> Result<Option<CuboidRegion>> {
    let r = (radius.ceil() as i32).saturating_add(1);
    if r < 1 {
        return Ok(None);
    }
    let delta = Point::new(r, r, r);
    let bounds = CuboidRegion::new(origin - delta, origin + delta);
    // Check the full allocation, including the one-cell border outside
    // the world. Clipping the read to the build height would hide overflow.
    bounds.checked_len()?;
    Ok(Some(bounds))
}

impl Morph {
    pub(super) fn parse(literal: &str, args: &mut Arguments) -> Result<Self> {
        let (erode, dilate) = match literal {
            "erode" => ((2, 1), (5, 1)),
            "dilate" => ((5, 1), (2, 1)),
            _ => (
                (args.optional_integer(3), args.optional_integer(1)),
                (
                    args.optional_integer(3),
                    args.integer("[numDilateIterations]", 1)?,
                ),
            ),
        };
        Ok(Self { erode, dilate })
    }

    pub(super) fn apply(
        self,
        call: &mut Call,
        origin: Point,
        radius: f64,
        mut mask: Option<&mut Mask>,
    ) -> Result<()> {
        let Some(bounds) = padded_bounds(origin, radius)? else {
            return Ok(());
        };
        let area = bounds.bounded(call.pos);
        let states = edit_session::read(call.source, area)?;
        let air = call.block("air")?;
        let mut classes = HashMap::new();
        let mut cells = Vec::with_capacity(bounds.checked_len()?);
        for point in bounds.points() {
            let state = area.index(point).map_or(air, |i| states[i]);
            let open = match classes.entry(state) {
                std::collections::hash_map::Entry::Occupied(e) => *e.get(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    let traits = &call.state.blocks.info(call.source, state)?.traits;
                    *e.insert(traits.air || traits.liquid)
                }
            };
            cells.push(Cell { state, open });
        }
        let width = bounds.size().x as usize;
        self.evolve(&mut cells, width, radius);
        // Every buffered position, including the border, reaches setBlock.
        // Preserve XYZ iteration order for partial writes under //limit.
        let lo = area.min();
        let hi = area.max();
        call.edit(|session| {
            for x in lo.x..=hi.x {
                for y in lo.y..=hi.y {
                    for z in lo.z..=hi.z {
                        let point = Point::new(x, y, z);
                        let previous = states[area.index(point).expect("point in area")];
                        let cell = cells[bounds.index(point).expect("point in buffer")];
                        session.queue_masked(
                            point,
                            cell.state,
                            Some(previous),
                            None,
                            mask.as_deref_mut(),
                        )?;
                    }
                }
            }
            Ok(())
        })?;
        Ok(())
    }

    fn evolve(self, cells: &mut Vec<Cell>, width: usize, radius: f64) {
        let mut next = cells.clone();
        let layer = width * width;
        let square = |axis: usize| (axis.abs_diff(width / 2) as f64).powi(2);
        for (erode, (minimum, iterations)) in [(true, self.erode), (false, self.dilate)] {
            for _ in 0..iterations {
                let mut changed = false;
                for y in 1..width - 1 {
                    for z in 1..width - 1 {
                        for x in 1..width - 1 {
                            if square(x) + square(y) + square(z) > radius * radius {
                                continue;
                            }
                            let i = y * layer + z * width + x;
                            let old = cells[i];
                            let result = if old.open == erode {
                                old
                            } else {
                                // Tie breaking follows North, East, South,
                                // West, Up, Down regardless of storage layout.
                                let neighbors = adjacent(cells, width, i);
                                replacement(old, neighbors, minimum)
                            };
                            next[i] = result;
                            changed |= result != old;
                        }
                    }
                }
                std::mem::swap(cells, &mut next);
                // Each operation is monotonic in the number of open cells.
                // Once stable, further passes cannot reveal another change.
                if !changed {
                    break;
                }
            }
        }
    }
}

fn adjacent<T: Copy>(cells: &[T], width: usize, i: usize) -> [T; 6] {
    let layer = width * width;
    [i - width, i + 1, i + width, i - 1, i + layer, i - layer].map(|index| cells[index])
}

fn replacement(old: Cell, neighbors: [Cell; 6], minimum: i32) -> Cell {
    let votes = std::array::from_fn(|i| {
        let cell = neighbors[i];
        if cell.open == old.open {
            0
        } else {
            1 + neighbors[..i]
                .iter()
                .filter(|other| **other == cell)
                .count() as i32
        }
    });
    winner(old, neighbors, minimum, votes)
}

/// First to reach the highest frequency wins. Every eligible face
/// contributes to the threshold even when the materials are mixed.
fn winner<T: Copy>(old: T, neighbors: [T; 6], minimum: i32, votes: [i32; 6]) -> T {
    let mut count = 0;
    let mut best = old;
    let mut frequency = 0;
    for (cell, vote) in neighbors.into_iter().zip(votes) {
        count += i32::from(vote > 0);
        if vote > frequency {
            frequency = vote;
            best = cell;
        }
    }
    if count >= minimum { best } else { old }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn padded_volume_is_bounded_even_without_a_configured_brush_maximum() {
        let center = Point::new(29_999_999, 319, -29_999_999);
        for radius in [128., f64::from(i32::MAX), f64::MAX] {
            assert!(padded_bounds(center, radius).is_err());
        }
        assert_eq!(
            padded_bounds(center, 2.)
                .unwrap()
                .unwrap()
                .checked_len()
                .unwrap(),
            343
        );
    }
    fn cell(raw: i32, open: bool) -> Cell {
        Cell {
            state: StateId::from_raw(raw).unwrap(),
            open,
        }
    }
    #[test]
    fn non_integer_morph_parameters_reach_the_last_converter() {
        use crate::command::arguments::FlagRules;
        let rules = FlagRules::from_usage("");
        let mut args = Arguments::parse(["2.5", "0", "3", "1"], rules).unwrap();
        assert!(
            matches!(Morph::parse("morph", &mut args), Err(crate::Error::Invalid { arg, .. }) if arg == "[numDilateIterations]")
        );
    }

    #[test]
    fn first_to_reach_frequency_wins_mixed_faces() {
        let solid = cell(1, false);
        let air = cell(0, true);
        let water = cell(2, true);
        let around = [air, water, solid, water, solid, air];
        assert_eq!(replacement(solid, around, 4), water);
        assert_eq!(replacement(solid, around, 5), solid);
        assert_eq!(replacement(air, around, 2), solid);
    }
    #[test]
    fn each_pass_uses_previous_cells_and_never_changes_its_border() {
        let air = cell(0, true);
        let stone = cell(1, false);
        let mut volume = vec![air; 125];
        volume[62] = stone;
        let mut morph = Morph {
            erode: (1, 0),
            dilate: (1, 1),
        };
        morph.evolve(&mut volume, 5, 1.);
        assert_eq!(volume.iter().filter(|c| **c == stone).count(), 7);
        morph.erode = (1, i32::MAX);
        morph.dilate = (6, 0);
        morph.evolve(&mut volume, 5, 1.);
        assert!(volume.iter().all(|c| *c == air));
    }
}
