// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! TransformUtil and ArbitraryShape. The expression also runs immediately
//! outside the selection when deciding whether a position belongs to a shell.
use crate::{
    Result, internal::expression::QuerySpace, math::BlockVector3 as Point, regions::CuboidRegion,
};

#[derive(Clone, Copy)]
pub(super) struct Coordinates {
    origin: [f64; 3],
    scale: [f64; 3],
}

fn components(point: Point) -> [f64; 3] {
    [point.x, point.y, point.z].map(f64::from)
}

impl Coordinates {
    pub(super) fn new(
        region: CuboidRegion,
        placement: Point,
        raw: bool,
        offset: bool,
        center: bool,
    ) -> Self {
        if raw || offset {
            return Self {
                origin: components(if raw { Point::ZERO } else { placement }),
                scale: [1.; 3],
            };
        }
        Self::bounds(components(region.min()), components(region.max()), center)
    }

    fn bounds(min: [f64; 3], max: [f64; 3], center: bool) -> Self {
        let origin = std::array::from_fn(|i| (min[i] + max[i]) * 0.5);
        let scale = std::array::from_fn(|i| {
            let delta = max[i] - origin[i];
            if center || delta == 0. { 1. } else { delta }
        });
        Self { origin, scale }
    }

    pub(super) fn input(self, point: Point) -> [f64; 3] {
        let position = components(point);
        std::array::from_fn(|i| (position[i] - self.origin[i]) / self.scale[i])
    }

    pub(super) fn query(self, space: QuerySpace, current: Point, point: [f64; 3]) -> Point {
        let base = components(current);
        let at = |i: usize| {
            match space {
                QuerySpace::World => point[i] * self.scale[i] + self.origin[i] + 0.5,
                QuerySpace::Absolute => point[i],
                QuerySpace::Relative => point[i] + base[i],
            }
            .floor() as i32
        };
        Point::new(at(0), at(1), at(2))
    }
}

// A custom region can return reversed bounds. Use both endpoints in
// their original order, just as Deform.Mode.UNIT_CUBE does.
#[fabric::java_export(class = "dev.rustfabric.worldedit.FormulaSpace", abi = "panama")]
fn normalize(values: &mut [f64]) -> bool {
    let &[x, y, z, u, v, w] = &*values else {
        return false;
    };
    let space = Coordinates::bounds([x, y, z], [u, v, w], false);
    values[..3].copy_from_slice(&space.origin);
    values[3..].copy_from_slice(&space.scale);
    true
}

#[test]
fn plugin_bounds_preserve_reversed_dimensions_and_flat_axes() {
    let mut row = [3., -100., 0., 0., -100., 5.];
    assert!(normalize(&mut row));
    assert_eq!(row, [1.5, -100., 2.5, -1.5, 1., 2.5]);
    assert!(!normalize(&mut row[..5]));
    assert_eq!(row, [1.5, -100., 2.5, -1.5, 1., 2.5]);
}

// Store evaluated and inside flags for each padded cell. Keep material
// values for the selection only. Long, thin shapes can have much more
// padding than interior, and positions in the padding are never written.
pub(super) struct Shell<T> {
    bounds: CuboidRegion,
    padded: CuboidRegion,
    flags: Vec<u64>,
    materials: Vec<Option<T>>,
}

impl<T: Copy> Shell<T> {
    pub(super) fn new(bounds: CuboidRegion) -> Result<Self> {
        let len = bounds.checked_len()?;
        let one = Point::new(1, 1, 1);
        let padded = CuboidRegion::new(bounds.min() - one, bounds.max() + one);
        // Reject saturated coordinates before allocating. For a fixed cell
        // count the longest, one-cell-wide line has the largest padded box.
        let cells = usize::try_from(padded.volume())
            .ok()
            .filter(|&n| {
                padded.min() + one == bounds.min()
                    && padded.max() - one == bounds.max()
                    && n <= 9 * (len + 2)
            })
            .ok_or_else(|| crate::Error::message("Too many blocks in the operation."))?;
        Ok(Self {
            bounds,
            padded,
            flags: vec![0; cells.div_ceil(32)],
            materials: vec![None; len],
        })
    }

    fn inside(
        &mut self,
        point: Point,
        read: &mut impl FnMut(Point) -> Result<Option<T>>,
    ) -> Result<bool> {
        let Some(i) = self.padded.index(point) else {
            return Ok(false);
        };
        let shift = (i % 32) * 2;
        let word = &mut self.flags[i / 32];
        match (*word >> shift) & 3 {
            0 => {
                let value = read(point)?;
                if let Some(index) = self.bounds.index(point) {
                    self.materials[index] = value;
                }
                *word |= (1 + u64::from(value.is_some())) << shift;
                Ok(value.is_some())
            }
            status => Ok(status == 2),
        }
    }

    pub(super) fn material(
        &mut self,
        point: Point,
        mut read: impl FnMut(Point) -> Result<Option<T>>,
    ) -> Result<Option<T>> {
        if !self.inside(point, &mut read)? {
            return Ok(None);
        }
        // Java short-circuits in this order. Expressions can retain mutable
        // variables, so changing evaluation order can change the result.
        for direction in [
            Point::EAST,
            -Point::EAST,
            Point::SOUTH,
            -Point::SOUTH,
            Point::UP,
            -Point::UP,
        ] {
            if !self.inside(point + direction, &mut read)? {
                return Ok(self
                    .bounds
                    .index(point)
                    .and_then(|index| self.materials[index]));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::internal::expression::Expression;

    #[test]
    fn padding_checks_extreme_positions_and_thin_selections_before_allocating() {
        for x in [i32::MIN, i32::MAX] {
            let p = Point::new(x, 0, 0);
            assert!(Shell::<()>::new(CuboidRegion::new(p, p)).is_err());
            assert!(Shell::<()>::new(CuboidRegion::new(Point::ZERO, p)).is_err());
        }
        for axis in [Point::EAST, Point::SOUTH, Point::UP] {
            let shell = Shell::<()>::new(CuboidRegion::new(Point::ZERO, axis * 31)).unwrap();
            assert_eq!(shell.flags.len(), (34_usize * 9).div_ceil(32));
        }
    }

    #[test]
    fn expressions_use_half_blocks_and_keep_flat_axes_invertible() {
        let region = CuboidRegion::new(Point::new(-2, -5, 7), Point::new(-1, -5, 9));
        let at = Coordinates::new(region, Point::ZERO, false, false, false);
        assert_eq!(at.input(region.min()), [-1., 0., -1.]);
        assert_eq!(at.input(region.max()), [1., 0., 1.]);
        assert_eq!(
            at.query(QuerySpace::World, Point::ZERO, [0., 0., 0.]),
            Point::new(-1, -5, 8)
        );
        assert_eq!(
            at.query(QuerySpace::Absolute, region.min(), [-0.5, 1., 2.]),
            Point::new(-1, 1, 2)
        );
        assert_eq!(
            at.query(QuerySpace::Relative, region.min(), [-0.5, 1., 2.]),
            Point::new(-3, -4, 9)
        );
    }

    #[test]
    fn selection_transform_and_hollow_counts_match_generation_commands() {
        let region = CuboidRegion::new(Point::new(30, 160, 30), Point::new(34, 162, 34));
        let placement = Point::new(32, 160, 32);
        let mut expression = Expression::compile("x*x+y*y+z*z<=1", &["x", "y", "z"]).unwrap();
        for (raw, offset, center, hollow, want) in [
            (false, false, false, true, 14),
            (true, false, false, false, 0),
            (false, true, false, false, 6),
            (false, false, true, false, 7),
            (true, true, true, false, 0),
        ] {
            let space = Coordinates::new(region, placement, raw, offset, center);
            let mut shell = Shell::new(region).unwrap();
            let mut read = |point| {
                Ok((expression.evaluate(&space.input(point), &()).unwrap() > 0.).then_some(point))
            };
            let mut count = 0;
            for point in region.points() {
                let result = if hollow {
                    shell.material(point, &mut read)
                } else {
                    read(point)
                }
                .unwrap();
                if let Some(material) = result {
                    assert_eq!(material, point);
                    count += 1;
                }
            }
            assert_eq!(count, want);
        }
    }

    #[test]
    fn hollow_queries_outside_clip_bounds_once_and_short_circuits() {
        use std::collections::HashSet;
        let bounds = CuboidRegion::new(Point::ZERO, Point::EAST);
        let mut shell = Shell::new(bounds).unwrap();
        let mut visited = HashSet::new();
        for point in bounds.points() {
            let material = shell
                .material(point, |p| {
                    assert!(visited.insert(p));
                    Ok((p != Point::EAST * 2).then_some(p))
                })
                .unwrap();
            assert_eq!(material, (point == Point::EAST).then_some(point));
        }
        assert_eq!(visited.len(), 8);
    }
}
