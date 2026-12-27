// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! SnapshotRestore groups positions in first-seen chunk order before
//! opening the first chunk. A restore visits each position at most once.
use super::{CuboidRegion, Error, Point, Result};
use fabric::server::blocks::StateId;

const END: u32 = u32::MAX;

pub(super) struct Groups {
    bounds: CuboidRegion,
    pub(super) first: Vec<u32>,
    next: Vec<u32>,
    before: Vec<StateId>,
}

fn storage<T>(len: usize) -> Result<Vec<T>> {
    let mut vec = Vec::new();
    vec.try_reserve_exact(len)
        .map_err(|_| Error::message("Too many blocks in the operation."))?;
    Ok(vec)
}

impl Groups {
    /// At most one link per cell, two indices per chunk, and an optional
    /// state per cell for buffered masked writes. Links are global snapshot
    /// indices and never reset when the input crosses a JNI batch boundary.
    pub(super) fn build(
        bounds: CuboidRegion,
        fill: Option<StateId>,
        capture: impl FnOnce(&mut dyn FnMut(Point, Option<StateId>)) -> Result<()>,
    ) -> Result<Self> {
        let cells = bounds.checked_len()?;
        let (min, max) = (bounds.min(), bounds.max());
        let (x, z) = (min.x >> 4, min.z >> 4);
        let width = ((max.x >> 4) - x + 1) as usize;
        let chunks = width * ((max.z >> 4) - z + 1) as usize;
        debug_assert!(chunks <= cells && cells < END as usize);
        let mut first = storage(chunks)?;
        let mut tail = storage(chunks)?;
        tail.resize(chunks, END);
        let mut next = storage(cells)?;
        next.resize(cells, END);
        let mut before = Vec::new();
        if let Some(id) = fill {
            before = storage(cells)?;
            before.resize(cells, id);
        }
        capture(&mut |p, state| {
            let index = bounds.index(p).unwrap();
            if let Some(id) = state {
                before[index] = id;
            }
            let key = ((p.z >> 4) - z) as usize * width + ((p.x >> 4) - x) as usize;
            let prev = std::mem::replace(&mut tail[key], index as u32);
            if prev == END {
                first.push(index as u32);
            } else {
                next[prev as usize] = index as u32;
            }
        })?;
        Ok(Self {
            bounds,
            first,
            next,
            before,
        })
    }

    pub(super) fn points(
        &self,
        mut row: u32,
    ) -> impl Iterator<Item = (Point, Option<StateId>)> + '_ {
        std::iter::from_fn(move || {
            if row == END {
                return None;
            }
            let i = row as usize;
            row = self.next[i];
            Some((self.bounds.point_at(i), self.before.get(i).copied()))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn links_and_buffered_mask_states_survive_batch_edges_in_first_seen_order() {
        let bounds = CuboidRegion::new(Point::new(-16, 0, 0), Point::new(16, 2000, 0));
        let air = StateId::from_raw(0).unwrap();
        let tag = StateId::from_raw(1).unwrap();
        let groups = Groups::build(bounds, Some(air), |add| {
            for (i, p) in bounds.points().enumerate() {
                if i == 0 || i > 65_535 {
                    add(p, Some(tag));
                }
            }
            Ok(())
        })
        .unwrap();
        let rows: Vec<_> = groups
            .first
            .iter()
            .flat_map(|&first| groups.points(first))
            .collect();
        let mut expected: Vec<_> = bounds
            .points()
            .enumerate()
            .filter(|(i, _)| *i == 0 || *i > 65_535)
            .map(|(_, p)| (p, Some(tag)))
            .collect();
        let mut order = Vec::new();
        for (p, _) in &expected {
            if !order.contains(&(p.x >> 4)) {
                order.push(p.x >> 4);
            }
        }
        expected.sort_by_key(|(p, _)| order.iter().position(|&x| x == p.x >> 4).unwrap());
        assert_eq!(rows, expected);
    }
    #[test]
    fn bound_and_capture_failures_do_not_produce_a_plan() {
        let huge = CuboidRegion::new(Point::ZERO, Point::new(i32::MAX, 0, 0));
        assert!(Groups::build(huge, None, |_| panic!("invalid range")).is_err());
        let small = CuboidRegion::new(Point::ZERO, Point::EAST);
        assert!(
            Groups::build(small, None, |add| {
                add(Point::ZERO, None);
                Err(Error::message("read failed"))
            })
            .is_err()
        );
    }
}
