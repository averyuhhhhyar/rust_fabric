// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Inclusive cuboids, following WorldEdit's CuboidRegion.
use crate::{Error, Result, math::BlockVector3 as Point};
use fabric::server::{
    blocks::{MAX_BATCH, Volume},
    commands::Position,
};

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub(crate) struct CuboidRegion {
    pub pos1: Point,
    pub pos2: Point,
}

impl CuboidRegion {
    pub const fn new(pos1: Point, pos2: Point) -> Self {
        Self { pos1, pos2 }
    }

    pub fn min(self) -> Point {
        self.pos1.min(self.pos2)
    }

    pub fn max(self) -> Point {
        self.pos1.max(self.pos2)
    }

    pub fn size(self) -> Point {
        self.max() - self.min() + Point::new(1, 1, 1)
    }

    pub fn volume(self) -> u64 {
        let size = self.size();
        (size.x as u64)
            .saturating_mul(size.y as u64)
            .saturating_mul(size.z as u64)
    }

    pub fn checked_len(self) -> Result<usize> {
        // Commands can come from untrusted input. Bound one in-memory selection
        // before computing offsets or allocating clipboard and history storage.
        if self.volume() > super::MAX_REGION_CELLS {
            return Err(Error::message("Too many blocks in the operation."));
        }
        Ok(self.volume() as usize)
    }

    pub fn translate(self, offset: Point) -> Self {
        Self::new(self.pos1 + offset, self.pos2 + offset)
    }

    pub fn bounded(self, pos: Position) -> Self {
        let clip = |p: Point| Point::new(p.x, p.y.clamp(pos.min_y, pos.max_y), p.z);
        Self::new(clip(self.pos1), clip(self.pos2))
    }

    pub fn resize(&mut self, amount: Point, contract: bool) {
        // A positive expansion moves the positive face. A positive contraction
        // moves the opposite face, preserving whichever corner the player set.
        let adjust = |a: &mut i32, b: &mut i32, change: i32| {
            let first = if (change > 0) != contract {
                *a >= *b
            } else {
                *a <= *b
            };
            let target = if first { a } else { b };
            *target = target.saturating_add(change);
        };
        adjust(&mut self.pos1.x, &mut self.pos2.x, amount.x);
        adjust(&mut self.pos1.y, &mut self.pos2.y, amount.y);
        adjust(&mut self.pos1.z, &mut self.pos2.z, amount.z);
    }

    pub fn contains(self, p: Point) -> bool {
        self.min().max(p) == p && self.max().min(p) == p
    }

    /// Array index in the X,Z,Y snapshot order.
    pub fn index(self, p: Point) -> Option<usize> {
        if !self.contains(p) {
            return None;
        }
        let s = self.size();
        let d = p - self.min();
        Some((d.y as usize * s.z as usize + d.z as usize) * s.x as usize + d.x as usize)
    }

    /// Inverse of index for a previously checked rectangular snapshot.
    pub fn point_at(self, index: usize) -> Point {
        debug_assert!(index < self.volume() as usize);
        let size = self.size();
        let row = index / size.x as usize;
        self.min()
            + Point::new(
                (index % size.x as usize) as i32,
                (row / size.z as usize) as i32,
                (row % size.z as usize) as i32,
            )
    }

    pub fn points(self) -> impl Iterator<Item = Point> {
        let (a, b) = (self.min(), self.max());
        (a.y..=b.y).flat_map(move |y| {
            (a.z..=b.z).flat_map(move |z| (a.x..=b.x).map(move |x| Point::new(x, y, z)))
        })
    }

    pub fn faces(self, vertical_only: bool) -> impl Iterator<Item = Self> {
        let (a, b) = (self.min(), self.max());
        [
            Self::new(a, Point::new(a.x, b.y, b.z)),
            Self::new(Point::new(b.x, a.y, a.z), b),
            Self::new(a, Point::new(b.x, b.y, a.z)),
            Self::new(Point::new(a.x, a.y, b.z), b),
            Self::new(a, Point::new(b.x, a.y, b.z)),
            Self::new(Point::new(a.x, b.y, a.z), b),
        ]
        .into_iter()
        .take(if vertical_only { 4 } else { 6 })
    }

    /// Split along the slowest possible axis. Concatenating the resulting
    /// snapshots is equivalent to reading the whole cuboid at once.
    pub fn tiles(self) -> impl Iterator<Item = Volume> {
        self.tiles_of(MAX_BATCH)
    }

    fn tiles_of(self, limit: usize) -> impl Iterator<Item = Volume> {
        let (a, b, s) = (self.min(), self.max(), self.size());
        let x_step = limit.min(s.x as usize);
        let z_step = (limit / x_step).min(s.z as usize);
        let y_step = (limit / (x_step * z_step)).min(s.y as usize);
        let step = Point::new(x_step as i32 - 1, y_step as i32 - 1, z_step as i32 - 1);
        (a.y..=b.y).step_by(y_step).flat_map(move |y| {
            (a.z..=b.z).step_by(z_step).flat_map(move |z| {
                (a.x..=b.x).step_by(x_step).map(move |x| {
                    let p = Point::new(x, y, z);
                    Volume {
                        min: p.into(),
                        max: (p + step).min(b).into(),
                    }
                })
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tiled_snapshots_preserve_order_and_index_for_every_axis() {
        let region = CuboidRegion::new(Point::new(4, -2, 5), Point::new(-3, 6, -2));
        let points: Vec<_> = region.points().collect();
        for (i, &p) in points.iter().enumerate() {
            assert_eq!(region.index(p), Some(i));
        }
        for cap in [1, 2, 6, 8, 9, 63, 64, 65, 128, 512, 1024] {
            let tiled = region.tiles_of(cap).flat_map(|volume| {
                assert!(volume.size().is_some_and(|n| n <= cap));
                CuboidRegion::new(volume.min.into(), volume.max.into()).points()
            });
            assert!(tiled.eq(points.iter().copied()));
        }
    }

    #[test]
    fn huge_input_does_not_allocate_or_wrap() {
        let region = CuboidRegion::new(
            Point::new(i32::MIN, 0, i32::MIN),
            Point::new(i32::MAX, 255, i32::MAX),
        );
        assert!(region.checked_len().is_err());
    }
}
