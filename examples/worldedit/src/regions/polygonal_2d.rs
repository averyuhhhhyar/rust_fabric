// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Inclusive block geometry for a WorldEdit polygonal region.

mod outline;
pub(crate) use outline::Outline;

use super::{CuboidRegion, Point};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub(super) struct Polygon {
    outline: Arc<Outline<Vec<(i32, i32)>>>,
    bounds: CuboidRegion,
}
impl Polygon {
    pub fn start(p: Point) -> Self {
        Self {
            outline: Arc::new(Outline::new(vec![(p.x, p.z)])),
            bounds: CuboidRegion::new(p, p),
        }
    }
    /// CylinderRegion passes its internal radii (including half a block)
    /// to Polygons.polygonizeCylinder. Integer translation follows flooring.
    /// Repeated projected points remain significant for CUI and extensions.
    pub(super) fn from_cylinder(shape: super::Round, convex: bool) -> crate::Result<Self> {
        let limit = super::MAX_REGION_CELLS;
        let too_large = || crate::Error::message("Too many blocks in the operation.");
        let radius = shape.radius();
        let span = |r: i32| (r as u64 + 1) * 2;
        let area = span(radius.x)
            .checked_mul(span(radius.z))
            .ok_or_else(too_large)?;
        if area > limit {
            return Err(too_large());
        }
        let (x, z) = (f64::from(radius.x) + 0.5, f64::from(radius.z) + 0.5);
        let n = (std::f64::consts::PI * (x * x + z * z).sqrt()).ceil() as usize;
        // Keep vertex storage within the byte budget of a single dense
        // state transfer. Check the hull's separate quadratic work first.
        if n > limit as usize * size_of::<u32>() / size_of::<(i32, i32)>() {
            return Err(too_large());
        }
        let bounds = shape.bounds();
        if convex {
            Self::check_hull_work(n, bounds)?;
        }
        let center = shape.primary();
        let project =
            |c: i32, delta: f64| c.checked_add(delta.floor() as i32).ok_or_else(too_large);
        let mut points = Vec::new();
        points.try_reserve_exact(n).map_err(|_| too_large())?;
        let mut min = Point::new(i32::MAX, bounds.min().y, i32::MAX);
        let mut max = Point::new(i32::MIN, bounds.max().y, i32::MIN);
        for i in 0..n {
            let angle = i as f64 * std::f64::consts::TAU / n as f64;
            let (sin, cos) = angle.sin_cos();
            let px = project(center.x, cos * x)?;
            let pz = project(center.z, sin * z)?;
            min.x = min.x.min(px);
            min.z = min.z.min(pz);
            max.x = max.x.max(px);
            max.z = max.z.max(pz);
            points.push((px, pz));
        }
        Ok(Self {
            outline: Arc::new(Outline::new(points)),
            bounds: CuboidRegion::new(min, max),
        })
    }

    /// Building a hull visits earlier vertices and up to roughly twice
    /// as many triangles. Bound this quadratic work separately from CUI.
    pub(super) fn check_hull_work(points: usize, bounds: CuboidRegion) -> crate::Result<()> {
        let levels = if bounds.min().y == bounds.max().y {
            1
        } else {
            2
        };
        let vertices = (points as u64).saturating_mul(levels);
        if vertices.saturating_mul(vertices).saturating_mul(3) > super::MAX_REGION_CELLS {
            return Err(crate::Error::message("Too many blocks in the operation."));
        }
        Ok(())
    }

    pub fn from_box(bounds: CuboidRegion) -> Self {
        let (a, b) = (bounds.min(), bounds.max());
        Self {
            outline: Arc::new(Outline::new(vec![
                (a.x, a.z),
                (a.x, b.z),
                (b.x, b.z),
                (b.x, a.z),
            ])),
            bounds: CuboidRegion::new(a, b),
        }
    }
    pub(super) fn primary(&self) -> Point {
        let (x, z) = self.vertices()[0];
        Point::new(x, self.bounds.min().y, z)
    }

    pub(super) fn clamp_height(&mut self, pos: fabric::server::commands::Position) {
        self.bounds = CuboidRegion::new(self.bounds.min(), self.bounds.max()).bounded(pos);
    }

    pub(super) fn resize(
        &mut self,
        changes: [Point; 2],
        contract: bool,
        pos: fabric::server::commands::Position,
    ) -> crate::Result<()> {
        // The command stores symmetric outset/inset axes as a pair. WorldEdit
        // emits both Y changes before X and Z. They remain applied even if
        // the first horizontal change then fails, before recalculate().
        for delta in changes {
            let y = if (delta.y > 0) == contract {
                &mut self.bounds.pos1.y
            } else {
                &mut self.bounds.pos2.y
            };
            // Recalculate sorts the signed Java endpoints before clipping them.
            *y = y.wrapping_add(delta.y);
        }
        if changes.iter().any(|p| p.x != 0 || p.z != 0) {
            return Err(crate::Error::message(if contract {
                "Polygons can only be contracted vertically."
            } else {
                "Polygons can only be expanded vertically."
            }));
        }
        self.clamp_height(pos);
        Ok(())
    }

    pub fn shift(&mut self, delta: Point) {
        for (x, z) in Arc::make_mut(&mut self.outline).edit() {
            *x = x.wrapping_add(delta.x);
            *z = z.wrapping_add(delta.z);
        }
        self.bounds = CuboidRegion::new(
            self.bounds.pos1.wrapping_add(delta),
            self.bounds.pos2.wrapping_add(delta),
        );
    }
    pub fn vertices(&self) -> &[(i32, i32)] {
        self.outline.points()
    }
    pub fn len(&self) -> usize {
        self.vertices().len()
    }
    pub fn bounds(&self) -> CuboidRegion {
        self.bounds
    }
    pub fn volume(&self) -> i64 {
        let bottom = self.bounds.pos1.y;
        let top = self.bounds.pos2.y;
        // Polygonal2DRegion may retain reversed Y edges if a horizontal
        // adjustment failed after an inset. Such a region contains no cells.
        if bottom > top {
            let area = volume(self.vertices(), 0, 0).unwrap_or(u64::MAX) as i64;
            return area.wrapping_mul(i64::from(top.wrapping_sub(bottom).wrapping_add(1)));
        }
        volume(self.vertices(), bottom, top).unwrap_or(u64::MAX) as i64
    }
    pub fn contains(&self, p: Point) -> bool {
        self.bounds.pos1.y <= self.bounds.pos2.y
            && self.bounds.contains(p)
            && self.outline.contains(p.x, p.z)
    }
    pub fn add(&mut self, p: Point, extend: bool) -> bool {
        let point = (p.x, p.z);
        let index = if extend && self.vertices().len() >= 3 {
            if self.vertices().contains(&point) {
                return false;
            }
            nearest(self.vertices(), point).0
        } else {
            if self.vertices().last() == Some(&point) {
                return false;
            }
            self.vertices().len()
        };
        Arc::make_mut(&mut self.outline).edit().insert(index, point);
        self.bounds = CuboidRegion::new(self.bounds.min().min(p), self.bounds.max().max(p));
        true
    }
}

// ExtendingPolygonal2DRegionSelector checks the closing edge first and
// retains the earlier edge when multiple distances are equal.
fn nearest<T: Copy + Into<(i32, i32)>>(points: &[T], point: (i32, i32)) -> (usize, f64) {
    let diff = |a: (i32, i32), b: (i32, i32)| {
        (
            f64::from(a.0) - f64::from(b.0),
            f64::from(a.1) - f64::from(b.1),
        )
    };
    let mut best = f64::INFINITY;
    let mut index = 0;
    let mut previous = points[points.len() - 1].into();
    for (i, &next) in points.iter().enumerate() {
        let next = next.into();
        let (dx, dz) = diff(next, previous);
        let length = (dx * dx + dz * dz).sqrt();
        let (x, z) = diff(point, previous);
        let (ux, uz) = (dx / length, dz / length);
        let projection = x * ux + z * uz;
        let distance = if projection <= 0. {
            (x * x + z * z).sqrt()
        } else if projection >= length {
            let (x, z) = diff(point, next);
            (x * x + z * z).sqrt()
        } else {
            (z * ux - x * uz).abs()
        };
        if distance < best {
            index = i;
            best = distance;
        }
        previous = next;
    }
    (index, best)
}

/// The mutable JVM selector owns its list. Search one borrowed snapshot
/// with the same closing-edge-first order as a command selection.
#[fabric::java_export(class = "dev.rustfabric.worldedit.SelectionEdges", abi = "panama")]
fn insertion(coordinates: &[i32], x: i32, z: i32) -> i32 {
    let (points, remainder) = coordinates.as_chunks::<2>();
    if points.len() < 3 || !remainder.is_empty() {
        return -2;
    }
    if points.contains(&[x, z]) {
        return -1;
    }
    let (index, distance) = nearest(points, (x, z));
    if distance < f64::from(i32::MAX) {
        i32::try_from(index).unwrap_or(-2)
    } else {
        -2
    }
}

#[cfg(test)]
mod selector_tests {
    use super::*;

    #[test]
    fn insertion_preserves_closing_edge_ties_and_duplicate_rejection() {
        let square = [-4, -4, 4, -4, 4, 4, -4, 4];
        assert_eq!(insertion(&square, 0, 0), 0);
        assert_eq!(insertion(&square, 5, -2), 2);
        assert_eq!(insertion(&square, 4, -4), -1);
        assert_eq!(insertion(&square[..7], 0, 0), -2);
        assert_eq!(insertion(&square[..4], 0, 0), -2);
        assert_eq!(insertion(&square, i32::MIN, i32::MAX), -2);
    }

    #[test]
    fn editing_or_moving_an_indexed_shape_preserves_existing_readers() {
        let mut poly = Polygon::start(Point::ZERO);
        for x in 1..=80 {
            assert!(poly.add(Point::new(x, 0, 0), false));
        }
        assert!(poly.add(Point::new(80, 0, 80), false));
        let p = Point::new(20, 0, 60);
        assert!(!poly.contains(p));
        let snapshot = poly.clone();
        assert!(Arc::ptr_eq(&poly.outline, &snapshot.outline));
        assert!(poly.add(Point::new(0, 0, 80), false));
        assert!(poly.contains(p));
        assert!(!snapshot.contains(p));
        let delta = Point::new(-200, 1, 200);
        poly.shift(delta);
        assert!(poly.contains(p + delta));
        assert!(!poly.contains(p));
        assert!(snapshot.contains(Point::new(80, 0, 80)));
    }

    #[test]
    fn polygon_bounds_cover_only_selected_columns_and_snapshots_are_immutable() {
        let mut poly = Polygon::start(Point::new(26, 158, 26));
        for p in [
            Point::new(30, 161, 26),
            Point::new(30, 160, 30),
            Point::new(25, 158, 31),
        ] {
            assert!(poly.add(p, false));
        }
        assert_eq!(poly.volume(), 104);
        assert_eq!(
            poly.bounds().points().filter(|&p| poly.contains(p)).count(),
            104
        );
        let snapshot = poly.clone();
        assert!(!poly.add(Point::new(26, 160, 26), true));
        assert!(poly.add(Point::new(28, 160, 24), true));
        assert_eq!(poly.vertices()[1], (28, 24));
        assert_eq!(snapshot.len(), 4);
        assert_eq!(snapshot.volume(), 104);
    }
}

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// Number of lattice points in the horizontal polygon times the inclusive
/// number of layers. As in WorldEdit, callers pass already-clamped world Y.
pub fn volume(points: &[(i32, i32)], min_y: i32, max_y: i32) -> Option<u64> {
    volume_from_pairs(points, min_y, max_y)
}

// Selection points are tuples. The Panama adapter borrows pairs of ints
// directly from the call. Convert one vertex at a time without a new list.
pub(crate) fn volume_from_pairs(
    points: &[impl Copy + Into<(i32, i32)>],
    min_y: i32,
    max_y: i32,
) -> Option<u64> {
    if points.len() < 3 {
        return Some(0);
    }
    let mut previous = (*points.last()?).into();
    let mut boundary = 0_u128;
    let mut twice_area = 0_i128;
    for &point in points {
        let (x, z) = point.into();
        let (px, pz) = previous;
        boundary += u128::from(gcd(x.abs_diff(px), z.abs_diff(pz)));
        twice_area += (i128::from(px) + i128::from(x)) * (i128::from(pz) - i128::from(z));
        previous = (x, z);
    }
    // Pick's theorem, counting both interior and edge points.
    let cells = (twice_area.unsigned_abs() + boundary) / 2 + 1;
    let layers = u128::from(max_y.abs_diff(min_y)) + 1;
    u64::try_from(cells.checked_mul(layers)?).ok()
}

/// Ray crossing with inclusive edges. Shared vertices toggle the result only once.
pub fn contains(points: &[(i32, i32)], x: i32, z: i32) -> bool {
    contains_in_pairs(points, x, z)
}

pub(crate) fn contains_in_pairs(points: &[impl Copy + Into<(i32, i32)>], x: i32, z: i32) -> bool {
    outline::direct(points, x, z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_matches_enumeration_for_inclusive_concave_shapes() {
        let mut shape = [(0, 0), (4, 0), (4, 1), (1, 1), (1, 4), (0, 4)];
        for _ in 0..2 {
            let cells = (-1..=5)
                .flat_map(|x| (-1..=5).map(move |z| (x, z)))
                .filter(|&(x, z)| contains(&shape, x, z))
                .count();
            assert_eq!(cells, 16);
            assert_eq!(volume(&shape, 3, -1), Some(80));
            shape.reverse();
        }
    }

    #[test]
    fn degeneracy_and_large_coordinates_do_not_wrap() {
        let triangle = [(0, 0), (0, 1), (1, 0)];
        assert_eq!(volume(&triangle, 0, 0), Some(3));
        assert_eq!(volume(&triangle[..2], 0, 0), Some(0));
        assert!(!contains(&triangle[..2], 0, 0));
        let (lo, hi) = (i32::MIN, i32::MAX);
        let square = [(lo, lo), (lo, hi), (hi, hi), (hi, lo)];
        assert_eq!(volume(&square, 0, 0), None);
        assert!(contains(&square, 0, 0));
    }
}
