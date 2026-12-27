// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! WorldEdit location values. An extent may be a world key or a caller-owned reference.

use crate::math::BlockVector3;
use std::f64::consts::TAU;

#[must_use]
#[derive(Clone, Copy, Debug)]
pub struct Location<E> {
    extent: E,
    position: [f64; 3],
    yaw: f32,
    pitch: f32,
}

impl<E> Location<E> {
    /// The default orientation points straight down, as in WorldEdit.
    pub const fn new(extent: E, position: [f64; 3]) -> Self {
        Self {
            extent,
            position,
            yaw: 0.0,
            pitch: 90.0,
        }
    }

    pub const fn extent(&self) -> &E {
        &self.extent
    }

    pub const fn position(&self) -> [f64; 3] {
        self.position
    }

    pub const fn yaw(&self) -> f32 {
        self.yaw
    }

    pub const fn pitch(&self) -> f32 {
        self.pitch
    }

    pub fn block_position(&self) -> BlockVector3 {
        let [x, y, z] = self.position.map(|v| v.floor() as i32);
        BlockVector3::new(x, y, z)
    }

    pub fn direction(&self) -> [f64; 3] {
        if self.yaw.is_nan() && self.pitch.is_nan() {
            return [0.0; 3];
        }
        let (sin_yaw, cos_yaw) = f64::from(self.yaw).to_radians().sin_cos();
        let (sin_pitch, cos_pitch) = f64::from(self.pitch).to_radians().sin_cos();
        project((sin_yaw, cos_yaw), (sin_pitch, cos_pitch))
    }

    /// Java's setExtent re-derives yaw and pitch from the previous direction.
    pub fn with_extent<F>(&self, extent: F) -> Location<F> {
        Location::new(extent, self.position).with_direction(self.direction())
    }

    pub fn with_position(self, position: [f64; 3]) -> Self {
        Self { position, ..self }
    }

    pub fn with_x(mut self, x: f64) -> Self {
        self.position[0] = x;
        self
    }

    pub fn with_y(mut self, y: f64) -> Self {
        self.position[1] = y;
        self
    }

    pub fn with_z(mut self, z: f64) -> Self {
        self.position[2] = z;
        self
    }

    pub fn with_angles(self, yaw: f32, pitch: f32) -> Self {
        Self { yaw, pitch, ..self }
    }

    pub fn with_direction(self, [x, y, z]: [f64; 3]) -> Self {
        let yaw = (((-x).atan2(z) + TAU) % TAU).to_degrees();
        let pitch = if x == 0.0 && z == 0.0 {
            if y > 0.0 { -90.0 } else { 90.0 }
        } else {
            (-y / (x * x + z * z).sqrt()).atan().to_degrees()
        };
        self.with_angles(yaw as f32, pitch as f32)
    }
}

/// Project the two sin/cos pairs. The JVM API supplies java.lang.Math inputs
/// because a one-ULP difference can change which block a caller reaches.
pub(crate) fn project(
    (sin_yaw, cos_yaw): (f64, f64),
    (sin_pitch, cos_pitch): (f64, f64),
) -> [f64; 3] {
    [-cos_pitch * sin_yaw, -sin_pitch, cos_pitch * cos_yaw]
}

impl<E: PartialEq> PartialEq for Location<E> {
    fn eq(&self, other: &Self) -> bool {
        // Java record comparison treats all NaNs alike and distinguishes ±0.
        fn equal(a: f64, b: f64) -> bool {
            a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
        }
        self.extent == other.extent
            && self
                .position
                .into_iter()
                .zip(other.position)
                .all(|(a, b)| equal(a, b))
            && equal(self.yaw.into(), other.yaw.into())
            && equal(self.pitch.into(), other.pitch.into())
    }
}

impl<E: Eq> Eq for Location<E> {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editing_a_location_preserves_its_source() {
        let start = Location::new("overworld", [-0.125, 27.99, 0.25]);
        let moved = start
            .with_extent("nether")
            .with_x(2.0)
            .with_y(-0.5)
            .with_z(4.2);
        assert_eq!(start.extent(), &"overworld");
        assert_eq!(start.block_position(), BlockVector3::new(-1, 27, 0));
        assert_eq!(moved.extent(), &"nether");
        assert_eq!(moved.position(), [2.0, -0.5, 4.2]);
        assert_eq!(moved.block_position(), BlockVector3::new(2, -1, 4));
    }

    #[test]
    fn facing_vectors_and_angle_wrapping() {
        let start = Location::new((), [0.0; 3]);
        assert_eq!(start.pitch(), 90.0);
        assert_eq!(start.with_direction([0.0, 1.0, 0.0]).pitch(), -90.0);
        for (direction, yaw) in [
            ([0.0, 0.0, 1.0], 0.0),
            ([-1.0, 0.0, 0.0], 90.0),
            ([0.0, 0.0, -1.0], 180.0),
            ([1.0, 0.0, 0.0], 270.0),
        ] {
            let facing = start.with_direction(direction);
            assert_eq!(facing.yaw(), yaw);
            for (a, b) in facing.direction().into_iter().zip(direction) {
                assert!((a - b).abs() < 1e-12);
            }
        }
        assert_eq!(start.with_angles(-90.0, 0.0).with_extent(1).yaw(), 270.0);
    }

    #[test]
    fn java_non_finite_conversions_and_comparisons() {
        let start = Location::new((), [f64::INFINITY, f64::NAN, f64::NEG_INFINITY]);
        assert_eq!(
            start.block_position(),
            BlockVector3::new(i32::MAX, 0, i32::MIN)
        );
        assert_eq!(start, start.with_y(-f64::NAN));
        assert_ne!(start.with_z(0.0), start.with_z(-0.0));
        let unknown = start.with_angles(f32::NAN, -f32::NAN);
        assert_eq!(unknown.direction(), [0.0; 3]);
        assert_eq!(unknown, unknown);
    }
}
