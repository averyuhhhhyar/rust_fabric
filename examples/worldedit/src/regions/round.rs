// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! EllipsoidRegion, SphereRegionSelector and CylinderRegion share their
//! inclusive block-radius geometry. Selection size reports geometric volume
//! while edits test actual block centers.
use super::{CuboidRegion, Point};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Ellipsoid,
    Sphere,
    Cylinder,
}

impl Kind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ellipsoid => "ellipsoid",
            Self::Sphere => "sphere",
            Self::Cylinder => "Cylinder",
        }
    }
    pub const fn message(self) -> &'static str {
        match self {
            Self::Ellipsoid => "Ellipsoid selector: left click=center, right click to extend",
            Self::Sphere => "Sphere selector: left click=center, right click to set radius",
            Self::Cylinder => "Cylindrical selector: Left click=center, right click to extend",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Round {
    pub kind: Kind,
    center: Point,
    radius: Point,
    bottom: i32,
    top: i32,
}

fn delta(a: i32, b: i32) -> i32 {
    a.abs_diff(b).min(i32::MAX as u32) as i32
}

impl Round {
    pub fn new(kind: Kind, center: Point) -> Self {
        Self {
            kind,
            center,
            radius: Point::ZERO,
            bottom: center.y,
            top: center.y,
        }
    }

    pub fn from_bounds(kind: Kind, bounds: CuboidRegion) -> Self {
        let a = bounds.min();
        let b = bounds.max();
        let midpoint = |x: i32, y: i32| ((i64::from(x) + i64::from(y)) / 2) as i32;
        let center = Point::new(midpoint(a.x, b.x), midpoint(a.y, b.y), midpoint(a.z, b.z));
        let mut shape = Self::new(kind, center);
        shape.radius = b - center;
        match kind {
            Kind::Cylinder => {
                shape.radius.y = 0;
                shape.bottom = a.y;
                shape.top = b.y;
            }
            Kind::Sphere => {
                let r = shape.radius;
                let n = r.x.max(r.y).max(r.z);
                shape.radius = Point::new(n, n, n);
            }
            Kind::Ellipsoid => {}
        }
        shape
    }

    /// Preserve earlier groups on the ordinary parity error, including
    /// vertical cylinder changes before an invalid horizontal direction.
    /// A coordinate overflow instead rejects the adjustment as a whole.
    pub(super) fn resize(&mut self, groups: &[[Point; 2]], contract: bool) -> crate::Result<()> {
        let mut next = *self;
        for &[a, b] in groups {
            let cylinder = self.kind == Kind::Cylinder;
            let odd = |u: i32, v: i32| (u ^ v) & 1 != 0;
            if odd(a.x, b.x) || odd(a.z, b.z) || !cylinder && odd(a.y, b.y) {
                *self = next;
                return Err(crate::Error::message(if cylinder {
                    "Cylinders changes must be even for each horizontal dimension."
                } else {
                    "Ellipsoid changes must be even for each dimension."
                }));
            }
            next.resize_even(a, b, contract)?;
        }
        *self = next;
        Ok(())
    }

    // Internal radii include half a block, so 1.5 contracts to 1 here.
    fn resize_even(&mut self, a: Point, b: Point, contract: bool) -> crate::Result<()> {
        let cylinder = self.kind == Kind::Cylinder;
        let unsafe_range = || crate::Error::message("Too many blocks in the operation.");
        let axis = |center: i32, radius: i32, first: i32, second: i32| {
            let sum = first.checked_add(second).ok_or_else(unsafe_range)?;
            let width = i64::from(first.checked_abs().ok_or_else(unsafe_range)?)
                + i64::from(second.checked_abs().ok_or_else(unsafe_range)?);
            // CylinderRegion accumulates absolute changes in BlockVector2,
            // unlike the floating-point accumulator used for ellipsoids.
            if cylinder && width > i64::from(i32::MAX) {
                return Err(unsafe_range());
            }
            let shift = i64::from(sum) / 2;
            let center = i64::from(center) + if contract { -shift } else { shift };
            let radius = if contract {
                (i64::from(radius) - width / 2).max(1)
            } else {
                i64::from(radius) + width / 2
            };
            if center - radius < i64::from(i32::MIN) || center + radius > i64::from(i32::MAX) {
                return Err(unsafe_range());
            }
            Ok((center as i32, radius as i32))
        };
        (self.center.x, self.radius.x) = axis(self.center.x, self.radius.x, a.x, b.x)?;
        (self.center.z, self.radius.z) = axis(self.center.z, self.radius.z, a.z, b.z)?;
        if cylinder {
            for dy in [a.y, b.y] {
                if contract {
                    if dy > 0 {
                        self.bottom = self.bottom.saturating_add(dy).min(self.top);
                    } else {
                        self.top = self.top.saturating_add(dy).max(self.bottom);
                    }
                } else if dy > 0 {
                    self.top = self.top.checked_add(dy).ok_or_else(unsafe_range)?;
                } else {
                    self.bottom = self.bottom.checked_add(dy).ok_or_else(unsafe_range)?;
                }
            }
            if self.top.abs_diff(self.bottom) >= i32::MAX as u32 {
                return Err(unsafe_range());
            }
        } else {
            (self.center.y, self.radius.y) = axis(self.center.y, self.radius.y, a.y, b.y)?;
        }
        Ok(())
    }

    pub(super) fn can_shift(self, delta: Point) -> bool {
        let c = self.center.wrapping_add(delta);
        let fits = |center: i32, r: i32| {
            center.checked_sub(r).is_some() && center.checked_add(r).is_some()
        };
        fits(c.x, self.radius.x)
            && fits(c.z, self.radius.z)
            && if self.kind == Kind::Cylinder {
                self.bottom.wrapping_add(delta.y) <= self.top.wrapping_add(delta.y)
            } else {
                fits(c.y, self.radius.y)
            }
    }

    pub fn shift(&mut self, delta: Point) {
        self.center = self.center.wrapping_add(delta);
        self.bottom = self.bottom.wrapping_add(delta.y);
        self.top = self.top.wrapping_add(delta.y);
    }

    pub fn extend(&mut self, point: Point) {
        if self.kind == Kind::Sphere {
            // SphereRegionSelector uses Vector3.distance, not the wrapping
            // integer squared length used in cuboid distance diagnostics.
            let square = |a: i32, b: i32| (f64::from(a) - f64::from(b)).powi(2);
            let r = (square(point.x, self.center.x)
                + square(point.y, self.center.y)
                + square(point.z, self.center.z))
            .sqrt()
            .ceil() as i32;
            self.radius = Point::new(r, r, r);
            return;
        }
        self.radius.x = self.radius.x.max(delta(point.x, self.center.x));
        self.radius.z = self.radius.z.max(delta(point.z, self.center.z));
        if self.kind == Kind::Cylinder {
            self.bottom = self.bottom.min(point.y);
            self.top = self.top.max(point.y);
        } else {
            self.radius.y = self.radius.y.max(delta(point.y, self.center.y));
        }
    }
    pub fn bounds(self) -> CuboidRegion {
        let mut lower = self.center - self.radius;
        let mut upper = self.center + self.radius;
        if self.kind == Kind::Cylinder {
            lower.y = self.bottom;
            upper.y = self.top;
        }
        CuboidRegion::new(lower, upper)
    }

    pub fn center(self) -> [f64; 3] {
        let y = if self.kind == Kind::Cylinder {
            f64::from(self.top.wrapping_add(self.bottom)) * 0.5
        } else {
            f64::from(self.center.y)
        };
        [f64::from(self.center.x), y, f64::from(self.center.z)]
    }

    pub(super) fn radius(self) -> Point {
        self.radius
    }

    pub fn primary(self) -> Point {
        Point::new(
            self.center.x,
            self.center()[1].floor() as i32,
            self.center.z,
        )
    }

    /// Region.getVolume uses BigDecimal.valueOf on fixed Java double
    /// constants and half-block radii, floors, then takes the low 64 bits.
    /// The result is for display only. Storage checks use the bounding box.
    pub fn volume(self) -> u64 {
        let diameter = |r: i32| 2 * i128::from(r) + 1;
        let area = diameter(self.radius.x) * diameter(self.radius.z);
        let (cells, numerator, denominator) = if self.kind == Kind::Cylinder {
            let height = self.top.wrapping_sub(self.bottom).wrapping_add(1);
            // Math.PI / 4
            (
                area * i128::from(height),
                3_141_592_653_589_793_i128,
                4_000_000_000_000_000_i128,
            )
        } else {
            // ((4.0 / 3.0) * Math.PI) / 8
            (
                area * diameter(self.radius.y),
                41_887_902_047_863_905_i128,
                80_000_000_000_000_000_i128,
            )
        };
        // All three diameters fit in 96 bits. Split before multiplying
        // so even the largest fractional product fits comfortably in i128.
        let whole = cells.div_euclid(denominator) * numerator;
        let fraction = cells.rem_euclid(denominator) * numerator / denominator;
        (whole + fraction) as u64
    }

    pub fn contains(self, p: Point) -> bool {
        let component = |v: i32, c: i32, r: i32| {
            let n = (f64::from(v) - f64::from(c)) / (f64::from(r) + 0.5);
            n * n
        };
        let x = component(p.x, self.center.x, self.radius.x);
        let z = component(p.z, self.center.z, self.radius.z);
        if self.kind == Kind::Cylinder {
            (self.bottom..=self.top).contains(&p.y) && x + z <= 1.
        } else {
            x + component(p.y, self.center.y, self.radius.y) + z <= 1.
        }
    }

    pub fn describe_center(self) -> String {
        let [x, y, z] = self.center();
        format!("({x:?}, {y:?}, {z:?})")
    }
    pub fn describe_radius(self) -> String {
        let Point { x, y, z } = self.radius;
        if self.kind == Kind::Cylinder {
            format!("({x}.0, {z}.0)")
        } else {
            format!("({x}.0, {y}.0, {z}.0)")
        }
    }

    pub fn explain(self, secondary: bool) -> String {
        let n = self.volume() as i64;
        let Point { x, z, .. } = self.radius;
        match (self.kind, secondary) {
            (Kind::Cylinder, false) => {
                format!("Starting a new cylindrical selection at {}.", self.center)
            }
            (Kind::Cylinder, true) => format!("Radius set to {x}/{z} blocks. ({n})"),
            (Kind::Sphere, true) => format!("Radius set to {x}.0 ({n})."),
            (_, false) => format!("Center position set to {}.", self.describe_center()),
            (Kind::Ellipsoid, true) => format!("Radius set to {} ({n}).", self.describe_radius()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decimal_volume_keeps_low_bits_without_weakening_edit_bounds() {
        for (kind, million, huge) in [
            (
                Kind::Ellipsoid,
                4_188_796_487_974_839_272_i64,
                -2_775_498_838_212_160_824_i64,
            ),
            (
                Kind::Cylinder,
                3_141_598_936_779_027_171,
                -5_162_396_563_984_780_670,
            ),
        ] {
            let mut shape = Round::new(kind, Point::ZERO);
            for (n, expected) in [(1_000_000, million), (i32::MAX, huge)] {
                shape.extend(Point::new(n, n, n));
                assert_eq!(shape.volume() as i64, expected);
                assert!(shape.bounds().checked_len().is_err());
            }
        }
    }

    #[test]
    fn stock_distance_extent_and_geometric_volume() {
        let first = Point::new(31, 159, 30);
        let second = Point::new(35, 163, 34);
        for (kind, size, volume, cells) in [
            (Kind::Ellipsoid, Point::new(9, 9, 9), 381, 389),
            (Kind::Sphere, Point::new(15, 15, 15), 1767, 1791),
            (Kind::Cylinder, Point::new(9, 5, 9), 318, 345),
        ] {
            let mut region = Round::new(kind, first);
            region.extend(second);
            assert_eq!(region.bounds().size(), size);
            assert_eq!(region.volume(), volume);
            assert!(region.contains(first));
            assert!(!region.contains(region.bounds().max()));
            assert_eq!(
                region
                    .bounds()
                    .points()
                    .filter(|p| region.contains(*p))
                    .count(),
                cells
            );
        }
    }
    #[test]
    fn sphere_replaces_radius_while_other_modes_extend() {
        let mut round = Round::new(Kind::Sphere, Point::ZERO);
        round.extend(Point::new(3, 4, 0));
        assert_eq!(round.radius, Point::new(5, 5, 5));
        round.extend(Point::new(90000, 0, 0));
        assert_eq!(round.radius.x, 90000);
        round.extend(Point::EAST);
        assert_eq!(round.radius, Point::new(1, 1, 1));
        let mut cylinder = Round::new(Kind::Cylinder, Point::new(-1, -29, -9));
        cylinder.extend(Point::new(11, -30, 15));
        cylinder.extend(Point::new(-1, -30, -9));
        assert_eq!(cylinder.center(), [-1., -29.5, -9.]);
        assert_eq!(cylinder.radius, Point::new(12, 0, 24));
        assert_eq!(cylinder.primary(), Point::new(-1, -30, -9));
    }
}
