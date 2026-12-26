// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Integer block coordinates, with a checked boundary at the game API.
mod block_map;
pub mod convolution;
pub(crate) mod height_map;
mod position_list;
pub(crate) mod transform;
pub use block_map::BlockMap;
use fabric::server::{blocks::BlockPos, commands::Position};
pub use position_list::PositionList;
use std::{
    fmt,
    ops::{Add, Mul, Neg, Sub},
};

#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct BlockVector3 {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BlockVector3 {
    pub const ZERO: Self = Self::new(0, 0, 0);
    pub const EAST: Self = Self::new(1, 0, 0);
    pub const UP: Self = Self::new(0, 1, 0);
    pub const SOUTH: Self = Self::new(0, 0, 1);

    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    /// Encode a WorldEdit coordinate as signed X:26, Z:26, Y:12 starting
    /// with the least-significant bits. This differs from Minecraft BlockPos.
    pub fn packed(self) -> Option<i64> {
        const HORIZONTAL: std::ops::RangeInclusive<i32> = -30_000_000..=30_000_000;
        if !HORIZONTAL.contains(&self.x)
            || !HORIZONTAL.contains(&self.z)
            || !(-2048..=2047).contains(&self.y)
        {
            return None;
        }
        const MASK: i64 = (1 << 26) - 1;
        Some(
            (i64::from(self.x) & MASK)
                | ((i64::from(self.z) & MASK) << 26)
                | (i64::from(self.y) << 52),
        )
    }

    pub const fn from_packed(value: i64) -> Self {
        // Arithmetic shifts sign-extend each coordinate independently.
        Self::new(
            ((value << 38) >> 38) as i32,
            (value >> 52) as i32,
            ((value << 12) >> 38) as i32,
        )
    }

    pub fn floor(pos: Position) -> Self {
        Self::new(
            pos.x.floor() as i32,
            pos.y.floor() as i32,
            pos.z.floor() as i32,
        )
    }

    pub fn min(self, other: Self) -> Self {
        Self::new(
            self.x.min(other.x),
            self.y.min(other.y),
            self.z.min(other.z),
        )
    }

    pub fn max(self, other: Self) -> Self {
        Self::new(
            self.x.max(other.x),
            self.y.max(other.y),
            self.z.max(other.z),
        )
    }

    pub fn scale(self, other: Self) -> Self {
        Self::new(
            self.x.saturating_mul(other.x),
            self.y.saturating_mul(other.y),
            self.z.saturating_mul(other.z),
        )
    }

    /// BlockVector3 placement and distance are signed Java int arithmetic.
    /// Region allocation bounds continue to use checked lengths.
    pub(crate) fn wrapping_add(self, offset: Self) -> Self {
        Self::new(
            self.x.wrapping_add(offset.x),
            self.y.wrapping_add(offset.y),
            self.z.wrapping_add(offset.z),
        )
    }

    pub(crate) fn wrapping_mul(self, factor: i32) -> Self {
        Self::new(
            self.x.wrapping_mul(factor),
            self.y.wrapping_mul(factor),
            self.z.wrapping_mul(factor),
        )
    }

    pub(crate) fn distance(self, other: Self) -> f64 {
        let square = |a: i32, b: i32| a.wrapping_sub(b).wrapping_pow(2);
        let distance = square(self.x, other.x)
            .wrapping_add(square(self.y, other.y))
            .wrapping_add(square(self.z, other.z));
        f64::from(distance).sqrt()
    }

    pub fn squared_length(self) -> f64 {
        let (x, y, z) = (f64::from(self.x), f64::from(self.y), f64::from(self.z));
        x * x + y * y + z * z
    }

    pub fn neighbors(self) -> [Self; 6] {
        [
            self + Self::EAST,
            self - Self::EAST,
            self + Self::SOUTH,
            self - Self::SOUTH,
            self - Self::UP,
            self + Self::UP,
        ]
    }

    pub fn in_world(self, pos: Position) -> bool {
        const EDGE: std::ops::Range<i32> = -30_000_000..30_000_000;
        EDGE.contains(&self.x)
            && EDGE.contains(&self.z)
            && (pos.min_y..=pos.max_y).contains(&self.y)
    }
}

impl fmt::Display for BlockVector3 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {}, {})", self.x, self.y, self.z)
    }
}

impl From<BlockVector3> for BlockPos {
    fn from(p: BlockVector3) -> Self {
        Self::new(p.x, p.y, p.z)
    }
}

impl From<BlockPos> for BlockVector3 {
    fn from(p: BlockPos) -> Self {
        Self::new(p.x, p.y, p.z)
    }
}

impl Add for BlockVector3 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self::new(
            self.x.saturating_add(rhs.x),
            self.y.saturating_add(rhs.y),
            self.z.saturating_add(rhs.z),
        )
    }
}

impl Sub for BlockVector3 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self::new(
            self.x.saturating_sub(rhs.x),
            self.y.saturating_sub(rhs.y),
            self.z.saturating_sub(rhs.z),
        )
    }
}

impl Neg for BlockVector3 {
    type Output = Self;
    fn neg(self) -> Self {
        Self::ZERO - self
    }
}

impl Mul<i32> for BlockVector3 {
    type Output = Self;
    fn mul(self, rhs: i32) -> Self {
        self.scale(Self::new(rhs, rhs, rhs))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn worldedit_distance_can_report_nan_without_altering_operation_bounds() {
        let p = BlockVector3::new(30_000_001, 1024, -30_000_000);
        assert!(p.distance(-p).is_nan());
        assert_eq!(BlockVector3::ZERO.distance(BlockVector3::new(0, 3, -4)), 5.);
    }

    #[test]
    fn extent_bounds_do_not_wrap_into_the_world() {
        let p = BlockVector3::new(i32::MAX, 0, i32::MIN);
        assert_eq!(p + BlockVector3::EAST, p);
        assert_eq!(p * 2, p);
        assert_eq!((-p).z, i32::MAX);
    }
}

#[cfg(test)]
mod packing_tests {
    use super::BlockVector3 as Point;

    #[test]
    fn packed_axes_use_worldedit_order_and_bounds() {
        assert_eq!(Point::EAST.packed(), Some(1));
        assert_eq!(Point::SOUTH.packed(), Some(1 << 26));
        assert_eq!(Point::UP.packed(), Some(1 << 52));
        assert_eq!(Point::new(-1, -1, -1).packed(), Some(-1));
        for x in [-30_000_000, -1, 0, 1, 30_000_000] {
            for y in [-2048, -1, 0, 1, 2047] {
                for z in [-30_000_000, -1, 0, 1, 30_000_000] {
                    let p = Point::new(x, y, z);
                    assert_eq!(Point::from_packed(p.packed().unwrap()), p);
                }
            }
        }
        for p in [
            Point::new(30_000_001, 0, 0),
            Point::new(0, 0, -30_000_001),
            Point::new(0, 2048, 0),
            Point::new(0, -2049, 0),
        ] {
            assert!(p.packed().is_none());
        }
    }
}
