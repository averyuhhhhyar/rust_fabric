// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Inclusive XZ point queries. A sampled cylinder can have thousands of edges.
//! Keep adjacent edges together so we can skip entire arcs of the outline.

use std::sync::OnceLock;

type Vertex = (i32, i32);
const LEAF: usize = 32;

/// Owned vertices for selections, or a borrowed flat array for one Panama page.
/// Only the first query on a large polygon builds an index.
#[derive(Debug)]
pub(crate) struct Outline<P> {
    points: P,
    index: OnceLock<Vec<Bounds>>,
}

impl<P: Clone> Clone for Outline<P> {
    fn clone(&self) -> Self {
        // A selection normally shares its Arc. Copy-on-write is about to
        // change the shape, so leave the cache with the existing readers.
        Self::new(self.points.clone())
    }
}

impl<P> Outline<P> {
    pub(crate) fn new(points: P) -> Self {
        Self {
            points,
            index: OnceLock::new(),
        }
    }

    pub(super) fn points(&self) -> &P {
        &self.points
    }

    pub(super) fn edit(&mut self) -> &mut P {
        self.index.take();
        &mut self.points
    }

    pub(crate) fn contains<V>(&self, x: i32, z: i32) -> bool
    where
        P: AsRef<[V]>,
        V: Copy + Into<Vertex>,
    {
        let points = self.points.as_ref();
        if points.len() <= LEAF {
            return direct(points, x, z);
        }
        let index = self.index.get_or_init(|| index(points));
        contains(points, x, z, index)
    }
}

// A run includes the preceding vertex, so it represents exactly points.len()
// edges. The first run starts with the closing edge. The tree is stored in
// preorder with one leaf per group and one fewer internal node than leaves.
#[derive(Clone, Copy, Debug)]
struct Bounds {
    min_x: i32,
    max_x: i32,
    min_z: i32,
    max_z: i32,
}

impl Bounds {
    fn at((x, z): Vertex) -> Self {
        Self {
            min_x: x,
            max_x: x,
            min_z: z,
            max_z: z,
        }
    }

    fn union(self, b: Self) -> Self {
        Self {
            min_x: self.min_x.min(b.min_x),
            max_x: self.max_x.max(b.max_x),
            min_z: self.min_z.min(b.min_z),
            max_z: self.max_z.max(b.max_z),
        }
    }
}

fn index(points: &[impl Copy + Into<Vertex>]) -> Vec<Bounds> {
    let nodes = points.len().div_ceil(LEAF) * 2 - 1;
    let mut tree = Vec::new();
    if tree.try_reserve_exact(nodes).is_err() {
        return tree; // The direct test needs no scratch allocation.
    }
    let last = points[points.len() - 1].into();
    tree.resize(nodes, Bounds::at(last));
    build(&mut tree, points, last);
    tree
}

fn build(tree: &mut [Bounds], points: &[impl Copy + Into<Vertex>], prev: Vertex) -> Bounds {
    tree[0] = if tree.len() == 1 {
        points
            .iter()
            .fold(Bounds::at(prev), |b, &p| b.union(Bounds::at(p.into())))
    } else {
        let left = points.len().div_ceil(LEAF) / 2;
        let at = left * LEAF;
        let a = build(&mut tree[1..2 * left], &points[..at], prev);
        let b = build(&mut tree[2 * left..], &points[at..], points[at - 1].into());
        a.union(b)
    };
    tree[0]
}

pub(super) fn direct(points: &[impl Copy + Into<Vertex>], x: i32, z: i32) -> bool {
    points.len() >= 3 && contains(points, x, z, &[])
}

fn contains(points: &[impl Copy + Into<Vertex>], x: i32, z: i32, tree: &[Bounds]) -> bool {
    let mut ray = Ray { x, z, odd: false };
    ray.on_edge(tree, points, points[points.len() - 1].into()) || ray.odd
}

/// Shoot toward +Z. An exact edge hit finishes the query immediately.
/// Otherwise each visited run contributes its crossing parity.
struct Ray {
    x: i32,
    z: i32,
    odd: bool,
}

impl Ray {
    fn on_edge(
        &mut self,
        tree: &[Bounds],
        points: &[impl Copy + Into<Vertex>],
        mut prev: Vertex,
    ) -> bool {
        let (x, z) = (self.x, self.z);
        if let Some(b) = tree.first() {
            if x < b.min_x || x > b.max_x || z > b.max_z {
                return false;
            }
            if z < b.min_z {
                // All edges are ahead. Every intermediate vertex occurs
                // twice in the half-open X tests, leaving just the endpoints.
                let end = points[points.len() - 1].into();
                self.odd ^= (prev.0 < x) != (end.0 < x);
                return false;
            }
            if b.min_x == b.max_x || b.min_z == b.max_z {
                // A connected axis-aligned chain covers its entire interval.
                return true;
            }
            if tree.len() > 1 {
                let left = points.len().div_ceil(LEAF) / 2;
                let at = left * LEAF;
                return self.on_edge(&tree[1..2 * left], &points[..at], prev)
                    || self.on_edge(&tree[2 * left..], &points[at..], points[at - 1].into());
            }
        }

        for &point in points {
            let current = point.into();
            let ((left, near), (right, far)) = if prev.0 < current.0 {
                (prev, current)
            } else {
                (current, prev)
            };
            prev = current;
            if !(left..=right).contains(&x) {
                continue;
            }
            let cross = (i128::from(z) - i128::from(near)) * (i128::from(right) - i128::from(left))
                - (i128::from(far) - i128::from(near)) * (i128::from(x) - i128::from(left));
            if cross == 0 && (near.min(far)..=near.max(far)).contains(&z) {
                return true;
            }
            if cross < 0 && x != left {
                self.odd = !self.odd;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_and_indexed_containment_agree_at_split_edges_and_degenerate_runs() {
        // Self-intersections, repeats, vertical and horizontal runs across
        // the leaf boundaries, and both traversal directions.
        let mut state = 19_u32;
        let mut coordinate = || {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            ((state >> 24) % 17) as i32 - 8
        };
        for n in [0, 1, 2, 3, 31, 32, 33, 63, 64, 65, 97, 129, 257, 1025] {
            let mut points: Vec<_> = (0..n)
                .map(|i| match i / LEAF % 4 {
                    0 => [coordinate(), coordinate()],
                    1 => [4, coordinate()],
                    2 => [coordinate(), 3],
                    _ => [-4, -5],
                })
                .collect();
            for _ in 0..2 {
                let shape = Outline::new(points.as_slice());
                for z in -9..=9 {
                    for x in -9..=9 {
                        assert_eq!(shape.contains(x, z), direct(&points, x, z), "{n} {x} {z}");
                    }
                }
                assert_eq!(shape.index.get().is_some(), n > LEAF);
                points.reverse();
            }
        }
    }

    #[test]
    fn shared_first_use_keeps_extreme_coordinates_and_the_closing_edge() {
        let (lo, hi) = (i32::MIN, i32::MAX);
        let mut points = vec![(hi, hi); 2 * LEAF];
        points.push((lo, hi));
        points.push((lo, lo));
        let outline = Outline::new(points);
        std::thread::scope(|scope| {
            for x in [lo, 0, hi - 1, hi] {
                let shared = &outline;
                scope.spawn(move || {
                    assert!(shared.contains(x, x));
                    assert!(shared.contains(x, hi));
                    assert_eq!(shared.contains(x, lo), x == lo);
                });
            }
        });
        assert_eq!(outline.index.get().unwrap().len(), 5);
    }
}
