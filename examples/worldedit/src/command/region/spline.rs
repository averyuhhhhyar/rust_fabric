// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! EditSession.drawSpline uses Kochanek–Bartels interpolation with zero
//! tension, continuity and bias. The ends repeat the outermost control point.
use super::{HashSet, Point};
use crate::{Error, Result};

#[derive(Clone, Copy)]
struct Axis {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
}

impl Axis {
    fn new(points: [Point; 4], coord: fn(Point) -> i32) -> Self {
        let [p, q, r, s] = points.map(|point| f64::from(coord(point)) + 0.5);
        Self {
            a: -0.5 * p + 1.5 * q - 1.5 * r + 0.5 * s,
            b: p - 2.5 * q + 2. * r - 0.5 * s,
            c: -0.5 * p + 0.5 * r,
            d: q,
        }
    }

    fn block(self, t: f64) -> i32 {
        (((self.a * t + self.b) * t + self.c) * t + self.d).floor() as i32
    }

    fn velocity(self, t: f64) -> f64 {
        (3. * self.a * t + 2. * self.b) * t + self.c
    }
}

struct Segment([Axis; 3]);

impl Segment {
    fn new(points: &[Point], i: usize) -> Self {
        let last = points.len() - 1;
        let window = [
            points[i.saturating_sub(1)],
            points[i],
            points[(i + 1).min(last)],
            points[(i + 2).min(last)],
        ];
        Self([
            Axis::new(window, |p| p.x),
            Axis::new(window, |p| p.y),
            Axis::new(window, |p| p.z),
        ])
    }

    fn length(&self) -> f64 {
        let speed = |t| {
            let [x, y, z] = self.0.map(|axis| axis.velocity(t));
            (x * x + y * y + z * z).sqrt()
        };
        // The upstream eight-point estimate visits 1/8 through 6/8 and
        // gives both endpoints half weight. A different sample count can
        // shift the rasterized curve by an entire block.
        let mut sum = speed(0.) / 2.;
        for i in 1..7 {
            sum += speed(f64::from(i) / 8.);
        }
        (sum + speed(1.) / 2.) / 8.
    }

    fn block(&self, t: f64) -> Point {
        let [x, y, z] = self.0.map(|axis| axis.block(t));
        Point::new(x, y, z)
    }
}

pub(super) fn sample(vertices: &[Point]) -> Result<HashSet<Point>> {
    if vertices.is_empty() {
        return Ok(HashSet::new());
    }
    let segments: Vec<_> = (0..vertices.len())
        .map(|i| Segment::new(vertices, i))
        .collect();
    let scale = segments.len() - 1;
    let length = segments[..scale].iter().map(Segment::length).sum::<f64>();
    // Vertices can repeatedly cross the same narrow selection. Bound
    // sampling independently of the volume of its bounding cuboid.
    if length > (16 * 1024 * 1024) as f64 {
        return Err(Error::message("Too many blocks in the operation."));
    }
    let mut path = HashSet::new();
    let step = 1. / length / 10.;
    let mut t = 0.;
    while t <= 1. {
        let pos = t * scale as f64;
        let index = pos as usize;
        path.insert(segments[index].block(pos - index as f64));
        t += step;
    }
    Ok(path)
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
                .map(|i| Segment::new(&vertices, i).length())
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
            assert_eq!(sample(&vertices).unwrap(), HashSet::from(expected));
        }
    }

    #[test]
    fn constant_path_has_one_sample() {
        assert_eq!(
            sample(&[Point::EAST; 3]).unwrap(),
            HashSet::from([Point::EAST])
        );
        assert!(sample(&[]).unwrap().is_empty());
    }
}
