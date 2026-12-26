// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Integer block coordinates, with a checked boundary at the game API.
pub(crate) mod transform;
use fabric::server::{blocks::BlockPos, commands::Position};
use std::{
    fmt,
    ops::{Add, Mul, Neg, Sub},
};

#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) struct BlockVector3 {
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
    fn extreme_coordinates_never_wrap_into_the_world() {
        let p = BlockVector3::new(i32::MAX, 0, i32::MIN);
        assert_eq!(p + BlockVector3::EAST, p);
        assert_eq!(p * 2, p);
        assert_eq!((-p).z, i32::MAX);
    }
}
