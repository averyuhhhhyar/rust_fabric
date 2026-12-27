// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! WorldEdit compass points in public enum order. Ties go to the last
//! matching direction, so clockwise rotation order must be kept separate.

use crate::math::BlockVector3;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Direction {
    North,
    East,
    South,
    West,
    Up,
    Down,
    NorthEast,
    NorthWest,
    SouthEast,
    SouthWest,
    WestNorthWest,
    WestSouthWest,
    NorthNorthWest,
    NorthNorthEast,
    EastNorthEast,
    EastSouthEast,
    SouthSouthEast,
    SouthSouthWest,
}

pub(crate) fn normalize([x, y, z]: [f64; 3]) -> [f64; 3] {
    let length = (x * x + y * y + z * z).sqrt();
    [x / length, y / length, z / length]
}

impl Direction {
    pub const ALL: [Self; 18] = {
        use Direction::*;
        [
            North,
            East,
            South,
            West,
            Up,
            Down,
            NorthEast,
            NorthWest,
            SouthEast,
            SouthWest,
            WestNorthWest,
            WestSouthWest,
            NorthNorthWest,
            NorthNorthEast,
            EastNorthEast,
            EastSouthEast,
            SouthSouthEast,
            SouthSouthWest,
        ]
    };

    fn raw(self) -> [f64; 3] {
        // Binary64 cos(pi/8) and sin(pi/8) from the enum's JVM constants.
        const C: f64 = 0.923_879_532_511_286_7;
        const S: f64 = 0.382_683_432_365_089_8;
        use Direction::*;
        match self {
            North => [0., 0., -1.],
            East => [1., 0., 0.],
            South => [0., 0., 1.],
            West => [-1., 0., 0.],
            Up => [0., 1., 0.],
            Down => [0., -1., 0.],
            NorthEast => [1., 0., -1.],
            NorthWest => [-1., 0., -1.],
            SouthEast => [1., 0., 1.],
            SouthWest => [-1., 0., 1.],
            WestNorthWest => [-C, 0., -S],
            WestSouthWest => [-C, 0., S],
            NorthNorthWest => [-S, 0., -C],
            NorthNorthEast => [S, 0., -C],
            EastNorthEast => [C, 0., -S],
            EastSouthEast => [C, 0., S],
            SouthSouthEast => [S, 0., C],
            SouthSouthWest => [-S, 0., C],
        }
    }

    pub fn block(self) -> BlockVector3 {
        // WorldEdit floors the original coordinates before normalization.
        let [x, y, z] = self.raw().map(|v| v.floor() as i32);
        BlockVector3::new(x, y, z)
    }

    pub fn unit(self) -> [f64; 3] {
        static UNIT: LazyLock<[[f64; 3]; 18]> =
            LazyLock::new(|| Direction::ALL.map(|d| normalize(d.raw())));
        UNIT[self as usize]
    }

    pub fn rotation(self) -> Option<u8> {
        use Direction::*;
        match self {
            South => Some(0),
            SouthSouthWest => Some(1),
            SouthWest => Some(2),
            WestSouthWest => Some(3),
            West => Some(4),
            WestNorthWest => Some(5),
            NorthWest => Some(6),
            NorthNorthWest => Some(7),
            North => Some(8),
            NorthNorthEast => Some(9),
            NorthEast => Some(10),
            EastNorthEast => Some(11),
            East => Some(12),
            EastSouthEast => Some(13),
            SouthEast => Some(14),
            SouthSouthEast => Some(15),
            Up | Down => None,
        }
    }

    /// WorldEdit uses half-open compass sectors and assigns the edge to the
    /// clockwise sector. The JVM adds the offset and takes the remainder in
    /// float precision before widening to normalize a negative angle.
    pub fn facing(yaw: f32, pitch: f32, offset: f32) -> Option<Self> {
        use Direction::*;
        if pitch > 67.5 {
            return Some(Down);
        }
        if pitch < -67.5 {
            return Some(Up);
        }
        let mut angle = f64::from((yaw + offset) % 360.);
        if angle < 0. {
            angle += 360.;
        }
        // Non-finite yaw and a tiny negative remainder rounded up to 360
        // do not match any of the JVM's sectors.
        if !(0.0..360.0).contains(&angle) {
            return None;
        }
        const COMPASS: [Direction; 9] = [
            South, SouthWest, West, NorthWest, North, NorthEast, East, SouthEast, South,
        ];
        Some(COMPASS[((angle + 22.5) / 45.) as usize])
    }

    pub fn closest(
        mut vector: [f64; 3],
        vertical: bool,
        allowed: impl Fn(Self) -> bool,
    ) -> Option<Self> {
        if !vertical {
            vector[1] = 0.;
        }
        let [x, y, z] = normalize(vector);
        let mut score = -2.;
        let mut best = None;
        for d in Self::ALL {
            if allowed(d) {
                let [dx, dy, dz] = d.unit();
                let dot = dx * x + dy * y + dz * z;
                if dot >= score {
                    score = dot;
                    best = Some(d);
                }
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::Direction::{self, *};
    #[test]
    fn player_compass_preserves_sector_edges_and_vertical_pitch() {
        let sectors = [
            South, SouthWest, West, NorthWest, North, NorthEast, East, SouthEast, South,
        ];
        for (i, pair) in sectors.windows(2).enumerate() {
            let edge = i as f32 * 45. + 22.5;
            assert_eq!(Direction::facing(edge.next_down(), 67.5, 0.), Some(pair[0]));
            assert_eq!(Direction::facing(edge, -67.5, 0.), Some(pair[1]));
            assert_eq!(Direction::facing(edge.next_up(), 0., 0.), Some(pair[1]));
            assert_eq!(Direction::facing(edge - 360., 0., 0.), Some(pair[1]));
        }
        assert_eq!(Direction::facing(0., 67.5_f32.next_up(), 180.), Some(Down));
        assert_eq!(
            Direction::facing(0., (-67.5_f32).next_down(), 180.),
            Some(Up)
        );
        assert_eq!(Direction::facing(-90., 0., -90.), Some(North));
        assert_eq!(Direction::facing(f32::NAN, 90., 0.), Some(Down));
        assert_eq!(Direction::facing(f32::NAN, 0., 0.), None);
        assert_eq!(Direction::facing(f32::INFINITY, 0., 0.), None);
        assert_eq!(Direction::facing(-f32::MIN_POSITIVE, 0., 0.), None);
    }

    #[test]
    fn ties_choose_later_values_and_zero_vectors_have_no_heading() {
        let cardinal = |direction| matches!(direction, North | East | South | West);
        assert_eq!(
            Direction::closest([1., 9., 1.], false, cardinal),
            Some(South)
        );
        assert_eq!(Direction::closest([0., 1., 0.], false, cardinal), None);
        assert_eq!(Direction::closest([0.; 3], true, |_| true), None);
        for (index, direction) in Direction::ALL.into_iter().enumerate() {
            assert_eq!(direction as usize, index);
            assert_eq!(
                Direction::closest(direction.unit(), true, |_| true),
                Some(direction)
            );
        }
    }
}
