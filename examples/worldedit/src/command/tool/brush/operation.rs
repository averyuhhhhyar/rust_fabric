// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! OperationFactoryBrush, RegionFactoryConverter and the set operations from
//! ApplyBrushCommands and PaintBrushCommands. Region visitors visit a point
//! once, unlike the symmetry-based sphere and cylinder generation brushes.
use super::{Arguments, Call, Error, Point, Result, double};
use crate::{Expected, command::layers, edit_session, function::Noise, regions::CuboidRegion};

pub(in crate::command) const NAMES: &[&str] = &["cuboid", "sphere", "cyl"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Geometry {
    Cuboid,
    Sphere,
    Cylinder,
}

impl Geometry {
    pub(super) fn parse(raw: &str) -> Result<Self> {
        match crate::internal::command::literal_key(raw).as_ref() {
            "cuboid" => Ok(Self::Cuboid),
            "sphere" => Ok(Self::Sphere),
            "cyl" | "cylinder" => Ok(Self::Cylinder),
            _ => Err(Error::invalid(
                "<shape>",
                format!("Not a known region type: {raw}"),
                Expected::Choices(NAMES),
            )),
        }
    }

    pub(super) fn bounds(self, center: Point, radius: f64) -> Result<CuboidRegion> {
        let (lo, hi) = if self == Self::Cuboid {
            let r = radius as i32;
            if r < 0 {
                return Err(Error::message("apothem => 0 required"));
            }
            (r, r)
        } else {
            // ToBlockPoint floors both endpoints, including at negative
            // centers. A fractional radius extends farther on the low side.
            (radius.ceil() as i32, radius.floor() as i32)
        };
        let offset = |r| Point::new(r, if self == Self::Cylinder { 0 } else { r }, r);
        let bounds = CuboidRegion::new(center - offset(lo), center + offset(hi));
        bounds.checked_len()?;
        Ok(bounds)
    }

    pub(super) fn points(
        self,
        bounds: CuboidRegion,
        center: Point,
        radius: f64,
    ) -> impl Iterator<Item = Point> {
        use crate::regions::VisitOrder;
        let order = match self {
            Self::Cuboid => VisitOrder::Cuboid,
            Self::Sphere => VisitOrder::Shaped,
            Self::Cylinder => VisitOrder::Columns,
        };
        order.points(bounds, move |point| self.contains(point - center, radius))
    }

    pub(super) fn contains(self, delta: Point, radius: f64) -> bool {
        let square = |n: i32| (f64::from(n) / (radius + 0.5)).powi(2);
        match self {
            Self::Cuboid => true,
            Self::Sphere => square(delta.x) + square(delta.y) + square(delta.z) <= 1.,
            Self::Cylinder => square(delta.x) + square(delta.z) <= 1.,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Mode {
    Set,
    Apply,
    Paint(f64),
}

impl Mode {
    pub(super) fn permission(self) -> &'static str {
        match self {
            Self::Set => "worldedit:brush.set",
            Self::Apply => "worldedit:brush.apply",
            Self::Paint(_) => "worldedit:brush.paint",
        }
    }
    pub(super) fn description(self) -> &'static str {
        if matches!(self, Self::Paint(_)) {
            "scatter replace blocks"
        } else {
            "set replace blocks"
        }
    }
}

pub(super) fn region(args: &mut Arguments) -> Result<(Geometry, f64)> {
    let shape = Geometry::parse(args.required("<shape>")?)?;
    let radius = if args.remaining() > 1 && !matches!(args.peek(), Some("set" | "forest" | "item"))
    {
        double(args.required("[radius]")?, "[radius]", "any double")?
    } else {
        5.
    };
    Ok((shape, radius))
}

pub(super) fn mode(literal: &str, args: &mut Arguments) -> Result<Mode> {
    let mode = match literal {
        "set" => return Ok(Mode::Set),
        "paint" => {
            let density = if matches!(args.peek(), Some("set" | "forest" | "item")) {
                20.
            } else {
                double(args.required("[density]")?, "[density]", "any double")?
            };
            Mode::Paint(density)
        }
        _ => Mode::Apply,
    };
    Ok(mode)
}

pub(super) struct Region {
    geometry: Geometry,
    origin: Point,
    radius: f64,
    bounds: CuboidRegion,
    surface: Option<(Vec<bool>, f64)>,
}

impl Region {
    pub(super) fn prepare(
        call: &mut Call,
        geometry: Geometry,
        mode: Mode,
        origin: Point,
        radius: f64,
    ) -> Result<Self> {
        let bounds = geometry.bounds(origin, radius)?;
        let mut result = Self {
            geometry,
            origin,
            radius,
            bounds,
            surface: None,
        };
        if let Mode::Paint(density) = mode {
            result.bounds = bounds.bounded(call.pos);
            let scan = CuboidRegion::new(result.bounds.min(), result.bounds.max() + Point::UP)
                .bounded(call.pos);
            let states = edit_session::read(call.source, scan)?;
            let mut ground = Vec::with_capacity(states.len());
            for state in states {
                ground.push(!call.state.blocks.info(call.source, state)?.traits.air);
            }
            result.surface = Some((ground, density));
        }
        Ok(result)
    }

    pub(super) fn visit(self, mut place: impl FnMut(Point) -> Result<()>) -> Result<()> {
        if let Some((ground, density)) = self.surface {
            // Regions.asFlatRegion retains the cylinder footprint. An
            // ellipsoid instead paints its entire horizontal bounding box.
            let mut noise = Noise::new();
            layers::visit(self.bounds, &ground, |point, _, _| {
                let offset = point - self.origin;
                if (self.geometry != Geometry::Cylinder
                    || self.geometry.contains(offset, self.radius))
                    && noise.sample(100.) <= density
                {
                    place(offset)?;
                }
                Ok(false)
            })
        } else {
            for point in self.geometry.points(self.bounds, self.origin, self.radius) {
                place(point - self.origin)?;
            }
            Ok(())
        }
    }
}

pub(super) fn biome(
    call: &mut Call,
    mut shape: Geometry,
    center: Point,
    radius: f64,
    column: bool,
    target: &fabric::server::biomes::Biome,
    mask: Option<&mut crate::function::Mask>,
) -> Result<()> {
    // A vertically expanded sphere uses a fixed-height cylinder.
    if column && shape == Geometry::Sphere {
        shape = Geometry::Cylinder;
    }
    let mut bounds = shape.bounds(center, radius)?;
    if column {
        bounds.pos1.y = call.pos.min_y;
        bounds.pos2.y = call.pos.max_y;
        bounds.checked_len()?;
    }
    let keys = call.source.biomes()?;
    let target = crate::command::biomes::resolve_argument(&keys, target.key(), "<biomeType>")?;
    call.edit(|session| {
        let rows = shape.points(bounds, center, radius).map(|p| (p, target));
        session.paint_biomes(rows, mask)?;
        Ok(())
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saturated_bounds_are_rejected_before_sampling_any_cells() {
        let center = Point::new(-29_999_999, -64, 29_999_999);
        for shape in [Geometry::Cuboid, Geometry::Cylinder, Geometry::Sphere] {
            for radius in [2147483647., f64::MAX] {
                assert!(shape.bounds(center, radius).is_err());
            }
        }
    }
    #[test]
    fn inclusive_radii_and_fractional_bounds_match_region_factories() {
        let center = Point::new(-37, 91, 10);
        for (shape, n) in [
            (Geometry::Cuboid, 125),
            (Geometry::Cylinder, 21),
            (Geometry::Sphere, 81),
        ] {
            let bounds = shape.bounds(center, 2.).unwrap();
            assert_eq!(shape.points(bounds, center, 2.).count(), n);
        }
        let sphere = Geometry::Sphere.bounds(center, 1.5).unwrap();
        assert_eq!(sphere.min(), center - Point::new(2, 2, 2));
        assert_eq!(sphere.max(), center + Point::new(1, 1, 1));
        assert!(Geometry::Sphere.bounds(center, 1000000.).is_err());
    }

    #[test]
    fn limited_region_brush_uses_region_factory_order() {
        let center = Point::new(-37, 91, 10);
        let prefix = |geometry: Geometry, radius| {
            let bounds = geometry.bounds(center, radius).unwrap();
            geometry
                .points(bounds, center, radius)
                .take(4)
                .map(|p| p - center)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            prefix(Geometry::Sphere, 1.),
            [
                Point::new(0, -1, -1),
                Point::new(-1, 0, -1),
                Point::new(0, 0, -1),
                Point::new(1, 0, -1),
            ]
        );
        assert_eq!(
            prefix(Geometry::Sphere, 1.5),
            [
                Point::new(0, 0, -2),
                Point::new(-1, -1, -1),
                Point::new(0, -1, -1),
                Point::new(1, -1, -1),
            ]
        );
        assert_eq!(
            prefix(Geometry::Cuboid, 1.),
            [
                Point::new(-1, -1, -1),
                Point::new(0, -1, -1),
                Point::new(1, -1, -1),
                Point::new(-1, -1, 0),
            ]
        );
        let bounds = CuboidRegion::new(center - Point::new(1, 1, 1), center + Point::new(1, 1, 1));
        let mut points = Geometry::Cylinder.points(bounds, center, 1.);
        assert_eq!(points.next(), Some(bounds.min()));
        assert_eq!(points.next(), Some(bounds.min() + Point::UP));
        assert_eq!(points.next(), Some(bounds.min() + Point::UP * 2));
    }
}
