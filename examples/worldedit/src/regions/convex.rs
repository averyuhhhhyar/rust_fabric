// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! ConvexPolyhedralRegion's incremental hull. Until a fourth vertex
//! leaves the original plane the hull consists of two opposing faces.
use super::{CuboidRegion, Point};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Debug)]
struct Triangle {
    vertices: [Point; 3],
    normal: [f64; 3],
    limit: f64,
}

fn dot([x, y, z]: [f64; 3], p: Point) -> f64 {
    x * f64::from(p.x) + y * f64::from(p.y) + z * f64::from(p.z)
}

impl Triangle {
    fn new(a: Point, b: Point, c: Point) -> Self {
        let delta = |p: Point| {
            [
                f64::from(p.x) - f64::from(a.x),
                f64::from(p.y) - f64::from(a.y),
                f64::from(p.z) - f64::from(a.z),
            ]
        };
        let [x, y, z] = delta(b);
        let [u, v, w] = delta(c);
        let cross = [y * w - z * v, z * u - x * w, x * v - y * u];
        let length = cross.iter().map(|n| n * n).sum::<f64>().sqrt();
        let normal = cross.map(|n| n / length);
        let limit = dot(normal, a).max(dot(normal, b)).max(dot(normal, c));
        Self {
            vertices: [a, b, c],
            normal,
            limit,
        }
    }
    fn above(&self, p: Point) -> bool {
        dot(self.normal, p) > self.limit
    }
}

fn collinear(a: Point, b: Point, c: Point) -> bool {
    let ab = b - a;
    let ac = c - a;
    ab.y.wrapping_mul(ac.z) == ab.z.wrapping_mul(ac.y)
        && ab.z.wrapping_mul(ac.x) == ab.x.wrapping_mul(ac.z)
        && ab.x.wrapping_mul(ac.y) == ab.y.wrapping_mul(ac.x)
}

// ConvexPolyhedralRegion's fourth noncoplanar vertex invalidates a
// face while lastTriangle still points to it. A clipboard made before
// the next rejection copies that plane. Source and clipboard probes
// then invalidate their own caches independently.
#[derive(Debug)]
struct InitialFace {
    face: Triangle,
    live: AtomicBool,
}

impl Clone for InitialFace {
    fn clone(&self) -> Self {
        Self {
            face: self.face.clone(),
            live: AtomicBool::new(self.live.load(Ordering::Relaxed)),
        }
    }
}

#[derive(Clone, Default, Debug)]
pub(super) struct Hull {
    initial: Option<InitialFace>,
    vertices: Vec<Point>,
    backlog: Vec<Point>,
    faces: Vec<Triangle>,
    bounds: Option<CuboidRegion>,
}

impl Hull {
    pub fn bounds(&self) -> Option<CuboidRegion> {
        if self.faces.is_empty() {
            None
        } else {
            self.bounds
        }
    }

    pub fn shift(&mut self, delta: Point) {
        self.initial = None;
        for vertex in self.vertices.iter_mut().chain(&mut self.backlog) {
            *vertex = *vertex + delta;
        }
        for face in &mut self.faces {
            let [a, b, c] = face.vertices;
            *face = Triangle::new(a + delta, b + delta, c + delta);
        }
        self.bounds = self.bounds.map(|region| region.translate(delta));
    }

    pub(super) fn center(&self) -> [f64; 3] {
        // ConvexPolyhedralRegion postpones coplanar vertices until they
        // can be added to the mesh. They are not yet part of centerAccum.
        let sum = self
            .vertices
            .iter()
            .copied()
            .fold(Point::ZERO, Point::wrapping_add);
        [sum.x, sum.y, sum.z].map(|v| f64::from(v) / self.vertices.len() as f64)
    }

    pub fn vertices(&self) -> Vec<Point> {
        self.vertices.iter().chain(&self.backlog).copied().collect()
    }

    // A CUI client previews one or two vertices before a face exists.
    // Editing the region continues to require a completed shape.
    pub(super) fn preview_bounds(&self) -> Option<CuboidRegion> {
        self.bounds
    }

    pub(super) fn faces(&self) -> impl Iterator<Item = [Point; 3]> + '_ {
        self.faces.iter().map(|triangle| triangle.vertices)
    }

    pub fn counts(&self) -> (usize, usize) {
        (self.vertices.len() + self.backlog.len(), self.faces.len())
    }

    fn contains_raw(&self, p: Point) -> bool {
        !self.faces.iter().any(|face| face.above(p))
    }

    pub(super) fn fresh(&self) -> bool {
        self.initial
            .as_ref()
            .is_some_and(|entry| entry.live.load(Ordering::Relaxed))
    }

    pub(super) fn clipped(&self, p: Point) -> bool {
        self.initial
            .as_ref()
            .is_some_and(|entry| entry.face.above(p))
    }

    pub fn contains(&self, p: Point) -> bool {
        if !self.bounds().is_some_and(|bounds| bounds.contains(p)) {
            return false;
        }
        let inside = self.contains_raw(p);
        if !inside
            && let Some(initial) = &self.initial
            && initial.live.load(Ordering::Relaxed)
            && !initial.face.above(p)
        {
            initial.live.store(false, Ordering::Relaxed);
        }
        inside
    }

    pub fn add(&mut self, p: Point) -> bool {
        self.initial = None;
        if self.vertices.contains(&p) || self.backlog.contains(&p) {
            return false;
        }
        if match self.vertices.as_slice() {
            [a, b] => collinear(*a, *b, p),
            [_, _, _] => self.contains_raw(p),
            _ => false,
        } {
            self.backlog.push(p);
            return true;
        }

        if self.vertices.len() == 3
            && let Some(face) = self.faces.iter().find(|f| f.above(p))
        {
            self.initial = Some(InitialFace {
                face: face.clone(),
                live: AtomicBool::new(true),
            });
        }
        self.vertices.push(p);
        self.bounds = Some(match self.bounds {
            None => CuboidRegion::new(p, p),
            Some(bounds) => CuboidRegion::new(bounds.min().min(p), bounds.max().max(p)),
        });
        if self.vertices.len() < 3 {
            return true;
        }
        if let [a, b, c] = self.vertices.as_slice() {
            self.faces
                .extend([Triangle::new(*a, *b, *c), Triangle::new(*a, *c, *b)]);
            return true;
        }

        // The undirected edges that occur once on visible triangles form
        // the horizon. Preserve the orientation of each surviving edge.
        let mut horizon = Vec::new();
        self.faces.retain(|face| {
            if !face.above(p) {
                return true;
            }
            let [a, b, c] = face.vertices;
            for (u, v) in [(a, b), (b, c), (c, a)] {
                if let Some(i) = horizon
                    .iter()
                    .position(|&edge| edge == (u, v) || edge == (v, u))
                {
                    horizon.remove(i);
                } else {
                    horizon.push((u, v));
                }
            }
            false
        });
        self.faces
            .extend(horizon.into_iter().map(|(u, v)| Triangle::new(u, v, p)));
        if !self.backlog.is_empty() {
            self.vertices.pop();
            for prior in std::mem::take(&mut self.backlog) {
                self.add(prior);
            }
            self.vertices.push(p);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tetrahedron_uses_face_planes_for_edits_and_bounds_for_report() {
        let mut hull = Hull::default();
        for vertex in [
            Point::new(26, 158, 26),
            Point::new(30, 158, 26),
            Point::new(27, 158, 30),
            Point::new(28, 162, 28),
        ] {
            assert!(hull.add(vertex));
            assert!(!hull.add(vertex));
        }
        assert_eq!(hull.counts(), (4, 4));
        let bounds = hull.bounds().unwrap();
        assert_eq!(bounds.volume(), 125);
        assert_eq!(bounds.points().filter(|&p| hull.contains(p)).count(), 23);
    }

    #[test]
    fn collinear_and_coplanar_backlog_does_not_expand_incomplete_bounds() {
        let mut hull = Hull::default();
        for vertex in [Point::ZERO, Point::EAST, Point::EAST * 2] {
            assert!(hull.add(vertex));
        }
        assert!(hull.bounds().is_none());
        assert!(hull.add(Point::SOUTH));
        assert!(hull.add(Point::SOUTH * 2));
        assert_eq!(hull.counts(), (5, 2));
        assert_eq!(hull.bounds().unwrap().volume(), 4);
        assert!(hull.add(Point::UP));
        assert!(hull.contains(Point::SOUTH * 2));
        assert!(hull.contains(Point::EAST * 2));
    }
}
