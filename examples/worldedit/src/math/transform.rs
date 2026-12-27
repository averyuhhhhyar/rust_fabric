// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! AffineTransform for clipboard operations and player-relative offsets.
//! Composition is post-multiplication, as in the Java implementation.
use super::BlockVector3 as Point;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Transform(pub(crate) [[f64; 3]; 3]);

impl Default for Transform {
    fn default() -> Self {
        Self([[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]])
    }
}

pub(crate) fn sin_cos(degrees: f64) -> (f64, f64) {
    // Returning exact zeros at quarter turns matters when a block coordinate
    // is floored after rotation. A tiny error would shift a whole plane.
    match degrees.rem_euclid(360.) {
        0. => (0., 1.),
        90. => (1., 0.),
        180. => (0., -1.),
        270. => (-1., 0.),
        _ => degrees.to_radians().sin_cos(),
    }
}

impl Transform {
    /// OffsetConverter uses the uncorrected facing vector from Location and
    /// an orthogonal up vector with exact quarter turns. The third column
    /// is the negative cross product of those two vectors.
    pub fn relative(yaw: f32, pitch: f32) -> Self {
        let [x, y, z] = crate::util::location::Location::new((), [0.; 3])
            .with_angles(yaw, pitch)
            .direction();
        let (sin, cos) = sin_cos(f64::from(yaw) + 90.);
        let (b, horizontal) = sin_cos(90. - f64::from(pitch));
        let (a, c) = (cos * horizontal, sin * horizontal);
        Self([
            [x, a, z * b - y * c],
            [y, b, x * c - z * a],
            [z, c, y * a - x * b],
        ])
    }

    pub(crate) fn combine(self, other: Self) -> Self {
        Self(std::array::from_fn(|row| {
            std::array::from_fn(|col| {
                self.0[row][0] * other.0[0][col]
                    + self.0[row][1] * other.0[1][col]
                    + self.0[row][2] * other.0[2][col]
            })
        }))
    }

    pub fn rotate(self, y: f64, x: f64, z: f64) -> Self {
        let (sy, cy) = sin_cos(-y);
        let (sx, cx) = sin_cos(-x);
        let (sz, cz) = sin_cos(-z);
        self.combine(Self([[cy, 0., sy], [0., 1., 0.], [-sy, 0., cy]]))
            .combine(Self([[1., 0., 0.], [0., cx, -sx], [0., sx, cx]]))
            .combine(Self([[cz, -sz, 0.], [sz, cz, 0.], [0., 0., 1.]]))
    }

    pub fn flip(self, axis: Point) -> Self {
        let sign = |i| if i == 0 { 1. } else { -1. };
        self.combine(Self([
            [sign(axis.x), 0., 0.],
            [0., sign(axis.y), 0.],
            [0., 0., sign(axis.z)],
        ]))
    }

    pub fn horizontal_flip(self) -> bool {
        self.0[0][0] * self.0[2][2] - self.0[0][2] * self.0[2][0] < 0.
    }

    pub fn vertical_flip(self) -> bool {
        self.0[1][1] < 0.
    }

    pub fn vector(self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        self.0.map(|[a, b, c]| a * x + b * y + c * z)
    }

    pub fn point(self, p: Point, offset: f64) -> Point {
        let [x, y, z] = self
            .vector([p.x, p.y, p.z].map(f64::from))
            .map(|v| (v + offset).floor() as i32);
        Point::new(x, y, z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quarter_turns_and_flips_are_exact_at_the_world_edge() {
        let point = Point::new(-29_999_999, 64, 24_456_905);
        let mut t = Transform::default();
        for _ in 0..4 {
            t = t.rotate(90., 0., 0.);
        }
        assert_eq!(t, Transform::default());
        assert_eq!(t.point(point, 0.), point);
        assert_eq!(t.flip(Point::UP).flip(Point::UP).point(point, 0.), point);
    }

    #[test]
    fn local_flip_happens_before_the_existing_rotation() {
        let transform = Transform::default().rotate(90., 0., 0.).flip(Point::EAST);
        assert_eq!(
            transform.point(Point::new(-2, 0, -2), 0.),
            Point::new(2, 0, 2)
        );
        assert!(transform.horizontal_flip());
        assert!(!transform.vertical_flip());
    }
}
