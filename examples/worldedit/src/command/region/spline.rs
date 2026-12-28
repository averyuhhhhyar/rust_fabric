// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! EditSession.drawSpline and //curve share Kochanek–Bartels interpolation.
//! The ends repeat the outermost control point.
mod interpolation;

use super::{Point, order::Path};
use crate::{Error, Result};

#[derive(Clone, Copy)]
struct Axis {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
}

impl Axis {
    fn new(points: [Point; 4], coord: fn(Point) -> i32, factors: [f64; 4]) -> Self {
        Self::fit(points.map(|point| f64::from(coord(point)) + 0.5), factors)
    }

    fn fit([p, q, r, s]: [f64; 4], [ta, tb, tc, td]: [f64; 4]) -> Self {
        Self {
            // Match the pinned order of vector products and additions.
            a: -ta * p + (ta - tb - tc + 2.) * q + (tb + tc - td - 2.) * r + td * s,
            b: 2. * ta * p + (-2. * ta + 2. * tb + tc - 3.) * q + (-2. * tb - tc + td + 3.) * r
                - td * s,
            c: -ta * p + (ta - tb) * q + tb * r,
            d: q,
        }
    }

    fn position(self, t: f64) -> f64 {
        ((self.a * t + self.b) * t + self.c) * t + self.d
    }

    fn block(self, t: f64) -> i32 {
        self.position(t).floor() as i32
    }

    fn velocity(self, t: f64) -> f64 {
        (3. * self.a * t + 2. * self.b) * t + self.c
    }
}

struct Segment([Axis; 3]);

impl Segment {
    fn new(points: &[Point], i: usize, factors: [f64; 4]) -> Self {
        let last = points.len() - 1;
        let window = [
            points[i.saturating_sub(1)],
            points[i],
            points[(i + 1).min(last)],
            points[(i + 2).min(last)],
        ];
        Self([
            Axis::new(window, |p| p.x, factors),
            Axis::new(window, |p| p.y, factors),
            Axis::new(window, |p| p.z, factors),
        ])
    }

    fn length(&self) -> f64 {
        self.range(0., 1.)
    }

    fn range(&self, start: f64, end: f64) -> f64 {
        let speed = |t| {
            let [x, y, z] = self.0.map(|axis| axis.velocity(t));
            (x * x + y * y + z * z).sqrt()
        };
        // The upstream eight-point estimate visits 1/8 through 6/8 and
        // gives both endpoints half weight. A different sample count can
        // shift the rasterized curve by an entire block.
        let width = end - start;
        let mut sum = speed(start) / 2.;
        for i in 1..7 {
            sum += speed(width * (f64::from(i) / 8.) + start);
        }
        (sum + speed(end) / 2.) * width / 8.
    }

    fn block(&self, t: f64) -> Point {
        let [x, y, z] = self.0.map(|axis| axis.block(t));
        Point::new(x, y, z)
    }
}

fn tangents([t, b, c]: [f64; 3], [u, v, w]: [f64; 3]) -> [f64; 4] {
    [
        (1. - t) * (1. + b) * (1. + c) / 2.,
        (1. - t) * (1. - b) * (1. - c) / 2.,
        (1. - u) * (1. + v) * (1. - w) / 2.,
        (1. - u) * (1. - v) * (1. + w) / 2.,
    ]
}

pub(super) fn sample(vertices: &[Point]) -> Result<Vec<Point>> {
    configured(vertices, [0., 0., 0., 10.], 10. * (16 * 1024 * 1024) as f64)
}

pub(super) fn configured(
    vertices: &[Point],
    settings: [f64; 4],
    budget: f64,
) -> Result<Vec<Point>> {
    let [t, b, c, quality] = settings;
    // Division by negative zero would make every subsequent sample negative infinity.
    if !settings.into_iter().all(f64::is_finite) || quality.is_sign_negative() {
        return Err(Error::message("Invalid spline settings."));
    }
    let factors = tangents([t, b, c], [t, b, c]);
    if vertices.is_empty() {
        return Ok(Vec::new());
    }
    let segments: Vec<_> = (0..vertices.len())
        .map(|i| Segment::new(vertices, i, factors))
        .collect();
    let scale = segments.len() - 1;
    let length = segments[..scale].iter().map(Segment::length).sum::<f64>();
    // Vertices can repeatedly cross the same narrow selection. Bound
    // sampling independently of the volume of its bounding cuboid.
    if !length.is_finite() || length * quality > budget {
        return Err(Error::message("Too many blocks in the operation."));
    }
    let mut path = Path::default();
    let step = 1. / length / quality;
    let mut t = 0.;
    while t <= 1. {
        let pos = t * scale as f64;
        let index = pos as usize;
        path.insert(segments[index].block(pos - index as f64));
        t += step;
    }
    Ok(path.points)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn four_vertices_match_worldedit_at_the_origin_and_far_from_spawn() {
        // Verified with the pinned KochanekBartelsInterpolation and Node.
        for base in [Point::ZERO, Point::new(-16_750_809, 155, 28_322_196)] {
            let vertices = [(0, 0, 0), (3, 0, 0), (0, 0, 3), (1, 3, 1)]
                .map(|(x, y, z)| base + Point::new(x, y, z));
            let length = (0..3)
                .map(|i| Segment::new(&vertices, i, [0.5; 4]).length())
                .sum::<f64>();
            assert_eq!(length.to_bits(), 0x4024_5251_4b70_152a);
            let expected = [
                (0, 0, 0),
                (1, 0, 0),
                (2, 0, 0),
                (3, 0, 0),
                (3, 0, 1),
                (2, 0, 1),
                (2, 0, 2),
                (1, 0, 2),
                (1, 0, 3),
                (0, 0, 3),
                (0, 1, 3),
                (0, 1, 2),
                (0, 2, 2),
                (1, 2, 2),
                (1, 2, 1),
                (1, 3, 1),
            ]
            .map(|(x, y, z)| base + Point::new(x, y, z));
            assert_eq!(sample(&vertices).unwrap(), expected);
        }
    }

    #[test]
    fn constant_path_has_one_sample() {
        assert_eq!(sample(&[Point::EAST; 3]).unwrap(), [Point::EAST]);
        assert!(sample(&[]).unwrap().is_empty());
    }
}
