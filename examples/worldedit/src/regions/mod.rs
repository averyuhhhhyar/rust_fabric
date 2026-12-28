// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! A selector keeps the player's original corner order. Bounds and snapshots
//! are normalized only when an operation needs them.
mod convex;
mod cuboid_region;
pub(crate) mod cui;
use convex::Hull;
use std::sync::Arc;
pub(crate) mod round;
use polygonal_2d::Polygon;
use round::{Kind, Round};

pub(crate) const MAX_REGION_CELLS: u64 = 16 * 1024 * 1024;

/// WorldEdit's region iterators advance the fastest coordinate first.
/// Cuboids use X/Z/Y, polygon and cylinder columns use Y/X/Z, and
/// the remaining regions use X/Y/Z. A limited edit observes this order.
#[derive(Clone, Copy)]
pub(crate) enum VisitOrder {
    Cuboid,
    Columns,
    Shaped,
}

impl VisitOrder {
    /// Commands and operation brushes share visitation order even when a
    /// brush radius is fractional. Columns have a constant horizontal mask.
    pub(crate) fn points(
        self,
        bounds: CuboidRegion,
        contains: impl Fn(Point) -> bool + Copy,
    ) -> impl Iterator<Item = Point> {
        let (min, max) = (bounds.min(), bounds.max());
        let columns = matches!(self, Self::Columns);
        let cuboid = matches!(self, Self::Cuboid);
        let (planes, rows, cells) = if cuboid {
            (min.y..=max.y, min.z..=max.z, min.x..=max.x)
        } else if columns {
            (min.z..=max.z, min.x..=max.x, min.y..=max.y)
        } else {
            (min.z..=max.z, min.y..=max.y, min.x..=max.x)
        };
        planes.flat_map(move |outer| {
            let cells = cells.clone();
            rows.clone()
                .filter(move |&middle| !columns || contains(Point::new(middle, min.y, outer)))
                .flat_map(move |middle| {
                    cells.clone().filter_map(move |inner| {
                        if cuboid {
                            return Some(Point::new(inner, outer, middle));
                        }
                        if columns {
                            return Some(Point::new(middle, inner, outer));
                        }
                        let point = Point::new(inner, middle, outer);
                        contains(point).then_some(point)
                    })
                })
        })
    }
}

/// The dense storage layout remains cuboidal, even for curved selections.
/// Check membership before consuming a pattern or emitting a mutation.
#[derive(Clone, Debug)]
pub(crate) struct Selection {
    pub bounds: CuboidRegion,
    pub round: Option<Round>,
    polygon: Option<Polygon>,
    hull: Option<Arc<Hull>>,
    // Freeze each iterator's initial condition for this request. Replays
    // over a detached state buffer must yield exactly the same positions.
    fresh: bool,
}

impl Selection {
    /// EditSession.center spans the truncated coordinates and each
    /// coordinate rounded to nearest with ties away from zero.
    pub fn center_blocks(&self) -> CuboidRegion {
        let [x, y, z] = if let Some(hull) = &self.hull {
            hull.center()
        } else if let Some(round) = self.round {
            round.center()
        } else {
            let sum = self.bounds.min().wrapping_add(self.bounds.max());
            [sum.x, sum.y, sum.z].map(|v| f64::from(v) / 2.)
        };
        CuboidRegion::new(
            Point::new(x as i32, y as i32, z as i32),
            Point::new(x.round() as i32, y.round() as i32, z.round() as i32),
        )
    }

    pub fn is_cuboid(&self) -> bool {
        self.round.is_none() && self.polygon.is_none() && self.hull.is_none()
    }

    /// Allow a signed translation of an entire axis. A split across
    /// the signed boundary would turn a short span into billions of cells.
    pub fn check_shift(&self, delta: Point) -> Result<()> {
        let safe = if let Some(round) = self.round {
            round.can_shift(delta)
        } else if self.polygon.is_some() {
            let a = self.bounds.min().wrapping_add(delta);
            let b = self.bounds.max().wrapping_add(delta);
            a.x <= b.x && a.z <= b.z
        } else {
            true
        };
        safe.then_some(())
            .ok_or_else(|| Error::message("Too many blocks in the operation."))
    }

    pub fn points(&self) -> impl Iterator<Item = Point> + '_ {
        let order = if self.is_cuboid() {
            VisitOrder::Cuboid
        } else if self.polygon.is_some() || self.round.is_some_and(|s| s.kind == Kind::Cylinder) {
            VisitOrder::Columns
        } else {
            VisitOrder::Shaped
        };
        let mut clipping = self.fresh;
        order
            .points(self.bounds, |point| self.fresh || self.contains(point))
            .filter(move |&p| {
                if !self.fresh {
                    return true;
                }
                let hull = self.hull.as_ref().expect("only hulls cache a first face");
                if clipping && hull.clipped(p) {
                    return false;
                }
                let inside = hull.contains(p);
                clipping &= inside;
                inside
            })
    }

    /// Regions.asFlatRegion preserves polygons and cylinders. Regions
    /// without their own column iterator use the whole bounding cuboid.
    pub fn covers_column(&self, point: Point) -> bool {
        let column = Point::new(point.x, self.bounds.min().y, point.z);
        if self.polygon.is_some() || self.round.is_some_and(|shape| shape.kind == Kind::Cylinder) {
            self.contains(column)
        } else {
            self.bounds.contains(column)
        }
    }

    /// The clipboard's region is cloned before the source traversal.
    /// Its only probes are source hits, so it cannot replace a cached
    /// clipping face by rejecting a point outside the true hull.
    pub(crate) fn copy_constraint(&self) -> impl Fn(Point) -> bool + use<> {
        let cached = self.hull.clone().filter(|_| self.fresh);
        move |p| !cached.as_ref().is_some_and(|hull| hull.clipped(p))
    }

    pub fn hull_vertices(&self) -> Option<Vec<Point>> {
        self.hull.as_deref().map(Hull::vertices)
    }

    pub fn hull_counts(&self) -> Option<(usize, usize)> {
        self.hull.as_deref().map(Hull::counts)
    }
    pub fn polygon_count(&self) -> Option<usize> {
        self.polygon.as_ref().map(Polygon::len)
    }
    pub fn contains(&self, point: Point) -> bool {
        if let Some(hull) = &self.hull {
            return hull.contains(point);
        }
        if let Some(poly) = &self.polygon {
            return poly.contains(point);
        }
        self.round.map_or_else(
            || self.bounds.contains(point),
            |shape| shape.contains(point),
        )
    }
    /// The command reports signed geometry, distinct from the normalized
    /// storage bounds used to check allocations and enumerate cells.
    pub fn reported_size(&self) -> Point {
        let mut size = self.bounds.size();
        if self.polygon.is_some() {
            size.y = self
                .bounds
                .pos2
                .y
                .wrapping_sub(self.bounds.pos1.y)
                .wrapping_add(1);
        }
        size
    }
    pub fn volume(&self) -> i64 {
        if let Some(poly) = &self.polygon {
            return poly.volume();
        }
        self.round
            .map_or_else(|| self.bounds.volume(), Round::volume) as i64
    }
}
impl From<CuboidRegion> for Selection {
    fn from(bounds: CuboidRegion) -> Self {
        Self {
            bounds,
            round: None,
            polygon: None,
            hull: None,
            fresh: false,
        }
    }
}
pub mod polygonal_2d;

pub(crate) use cuboid_region::CuboidRegion;

use crate::{Error, Result, math::BlockVector3 as Point};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum SelectionMode {
    #[default]
    Cuboid,
    Extend,
    Round(Kind),
    Convex,
    Polygon {
        extend: bool,
    },
}

impl SelectionMode {
    pub fn parse(key: &str) -> Option<Self> {
        match crate::internal::command::literal_key(key).as_ref() {
            "cuboid" => Some(Self::Cuboid),
            "extend" => Some(Self::Extend),
            "poly" => Some(Self::Polygon { extend: false }),
            "polyextend" => Some(Self::Polygon { extend: true }),
            "ellipsoid" => Some(Self::Round(Kind::Ellipsoid)),
            "convex" | "hull" | "polyhedron" => Some(Self::Convex),
            "cyl" => Some(Self::Round(Kind::Cylinder)),
            "sphere" => Some(Self::Round(Kind::Sphere)),
            _ => None,
        }
    }

    pub const fn message(self) -> &'static str {
        match self {
            Self::Polygon { extend: false } => {
                "2D polygon selector: Left/right click to add a point."
            }
            Self::Polygon { extend: true } => {
                "2D polygon selector: left click for a starting point, right click to extend"
            }
            Self::Convex => {
                "Convex polyhedral selector: Left click=First vertex, right click to add more."
            }
            Self::Round(kind) => kind.message(),
            Self::Cuboid => "Cuboid: left click for point 1, right click for point 2",
            Self::Extend => "Cuboid: left click for a starting point, right click to extend",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Selector {
    mode: SelectionMode,
    pub(crate) assigned: bool,
    // An explicit mode selection or clear is also a CUI setup request,
    // even when the resulting selector is geometrically identical.
    pub(crate) setup_epoch: u32,
    // Symmetric changes can alter a radius while both points stay fixed.
    // Round selectors describe the shape again without the setup packet.
    round_epoch: u32,
    polygon: Option<Polygon>,
    hull: Option<Arc<Hull>>,
    round: Option<Round>,
    pub primary: Option<Point>,
    pub secondary: Option<Point>,
}

/// Unlike a completed region, a live selector may have a single vertex or
/// no primary point. Borrow the exact vertex order, including repeated XZs.
pub(crate) struct PolygonView<'a> {
    pub vertices: &'a [(i32, i32)],
    pub height: [i32; 2],
}

impl Selector {
    pub(crate) fn mode(&self) -> SelectionMode {
        self.mode
    }

    pub(crate) fn write_mesh(&self, tail: &mut [i32]) -> std::result::Result<[i32; 3], i32> {
        if let Some(hull) = &self.hull {
            return hull.write_mesh(tail);
        }
        *tail.first_mut().ok_or(-9)? = 0;
        Ok([0; 3])
    }

    pub(crate) fn round_view(&self) -> Option<[Point; 2]> {
        self.round.map(Round::frame)
    }

    pub(crate) fn polygon_view(&self) -> PolygonView<'_> {
        match &self.polygon {
            Some(polygon) => {
                let bounds = polygon.bounds();
                PolygonView {
                    vertices: polygon.vertices(),
                    height: [bounds.pos1.y, bounds.pos2.y],
                }
            }
            None => PolygonView {
                vertices: &[],
                height: [0, 0],
            },
        }
    }

    pub(crate) fn previewable(&self) -> bool {
        self.assigned && matches!(self.mode, SelectionMode::Cuboid | SelectionMode::Extend)
    }
    /// Preserve the current selector kind across a world change, without
    /// carrying over any corners, vertices or dimension-specific bounds.
    pub(crate) fn unassigned(&self) -> Self {
        Self::empty(self.mode)
    }

    pub(crate) fn empty(mode: SelectionMode) -> Self {
        Self {
            mode,
            ..Self::default()
        }
    }
    /// PlacementType.POS1 consults the selector, independently of whether
    /// its full region is defined. A cylinder alone requires a radius.
    pub(crate) fn placement_primary(&self) -> Option<Point> {
        match self.mode {
            SelectionMode::Round(Kind::Cylinder) if self.secondary.is_none() => None,
            SelectionMode::Round(_) => Some(self.round.map_or(Point::ZERO, Round::primary)),
            _ => self.primary,
        }
    }

    /// PlacementType.MIN and MAX use the completed region, not the last
    /// two clicks. Polygon edges preserve their order after a failed inset.
    pub(crate) fn placement_corners(&self) -> Option<(Point, Point)> {
        let region = self.selection().ok()?;
        let bounds = region.bounds;
        Some(if region.polygon.is_some() {
            (bounds.pos1, bounds.pos2)
        } else {
            (bounds.min(), bounds.max())
        })
    }

    pub fn region(&self) -> Result<CuboidRegion> {
        let selection = self.selection()?;
        if !selection.is_cuboid() {
            return Err(Error::message("A cuboid selection is required."));
        }
        Ok(selection.bounds)
    }

    pub fn selection(&self) -> Result<Selection> {
        if let Some(hull) = &self.hull {
            let bounds = hull
                .bounds()
                .ok_or_else(|| Error::message("Make a region selection first."))?;
            return Ok(Selection {
                bounds,
                round: None,
                polygon: None,
                hull: Some(hull.clone()),
                fresh: hull.fresh(),
            });
        }
        if let Some(poly) = &self.polygon {
            if poly.len() < 3 {
                return Err(Error::message("Make a region selection first."));
            }
            return Ok(Selection {
                bounds: poly.bounds(),
                round: None,
                polygon: Some(poly.clone()),
                hull: None,
                fresh: false,
            });
        }
        let (a, b) = self
            .primary
            .zip(self.secondary)
            .ok_or_else(|| Error::message("Make a region selection first."))?;
        Ok(Selection {
            bounds: self
                .round
                .map_or_else(|| CuboidRegion::new(a, b), Round::bounds),
            round: self.round,
            polygon: None,
            hull: None,
            fresh: false,
        })
    }

    pub fn select(&mut self, region: CuboidRegion) {
        self.assigned = true;
        if matches!(
            self.mode,
            SelectionMode::Convex | SelectionMode::Round(_) | SelectionMode::Polygon { .. }
        ) {
            self.polygon = None;
            self.hull = None;
            self.mode = SelectionMode::Cuboid;
            self.round = None;
        }
        self.primary = Some(region.pos1);
        self.secondary = Some(region.pos2);
    }

    /// Resize the active selector in command order. Syntax is already
    /// validated, but a later shape-specific error can follow a valid change.
    pub fn resize(
        &mut self,
        groups: &[[Point; 2]],
        contract: bool,
        pos: fabric::server::commands::Position,
    ) -> Result<i64> {
        let original = self.selection()?;
        let before = original.volume();
        let after = if let Some(shape) = &mut self.round {
            let result = shape.resize(groups, contract);
            // An odd later group leaves earlier valid changes in place.
            // Keep the cached center and revision consistent with the
            // geometry, even though the command reports an error.
            if result.is_ok() || shape.bounds() != original.bounds {
                self.primary = Some(shape.primary());
                self.round_epoch = self.round_epoch.wrapping_add(1);
            }
            result?;
            shape.volume() as i64
        } else if let Some(poly) = &mut self.polygon {
            for &changes in groups {
                poly.resize(changes, contract, pos)?;
            }
            self.primary = Some(poly.primary());
            self.setup_epoch = self.setup_epoch.wrapping_add(1);
            poly.volume()
        } else if self.hull.is_some() {
            return Err(Error::message(if contract {
                "Cannot contract a convex polyhedral region."
            } else {
                "Cannot expand a convex polyhedral region."
            }));
        } else {
            let mut region = original.bounds;
            for changes in groups {
                for &delta in changes {
                    region.resize(delta, contract);
                }
                region = region.bounded(pos);
            }
            self.select(region);
            self.setup_epoch = self.setup_epoch.wrapping_add(1);
            region.volume() as i64
        };
        Ok(if contract {
            before.wrapping_sub(after)
        } else {
            after.wrapping_sub(before)
        })
    }

    pub fn shift_groups(
        &mut self,
        groups: &[[Point; 2]],
        pos: fabric::server::commands::Position,
    ) -> Result<()> {
        if let [[delta, _]] = groups {
            return self.shift(*delta, pos);
        }
        let mut next = self.clone();
        for &[delta, _] in groups {
            next.shift(delta, pos)?;
        }
        *self = next;
        Ok(())
    }

    pub fn shift(&mut self, delta: Point, pos: fabric::server::commands::Position) -> Result<()> {
        let old = self.selection()?;
        if old.is_cuboid() {
            self.select(old.bounds.translate(delta).bounded(pos));
            self.setup_epoch = self.setup_epoch.wrapping_add(1);
            return Ok(());
        }
        old.check_shift(delta)?;
        drop(old);
        self.shift_shape(delta);
        if self.round.is_some() {
            self.round_epoch = self.round_epoch.wrapping_add(1);
        } else {
            self.setup_epoch = self.setup_epoch.wrapping_add(1);
        }
        if let Some(poly) = &mut self.polygon {
            poly.clamp_height(pos);
            self.primary = Some(poly.primary());
        }
        Ok(())
    }

    fn shift_shape(&mut self, delta: Point) {
        if let Some(shape) = &mut self.round {
            shape.shift(delta);
        }
        if let Some(poly) = &mut self.polygon {
            poly.shift(delta);
        }
        if let Some(hull) = &mut self.hull {
            Arc::make_mut(hull).shift(delta);
        }
        let translate = |p: Point| {
            if self.hull.is_some() {
                p + delta
            } else {
                p.wrapping_add(delta)
            }
        };
        self.primary = self.primary.map(translate);
        self.secondary = self.secondary.map(translate);
    }

    pub fn clear(&mut self) {
        self.setup_epoch = self.setup_epoch.wrapping_add(1);
        self.assigned = true;
        self.polygon = None;
        self.hull = None;
        self.round = None;
        self.primary = None;
        self.secondary = None;
    }

    pub fn convert(
        &mut self,
        mode: SelectionMode,
        pos: fabric::server::commands::Position,
    ) -> Result<()> {
        // Prepare the sampled footprint before clearing the old selection.
        let mut projected = None;
        if matches!(mode, SelectionMode::Convex | SelectionMode::Polygon { .. })
            && let Some(shape) = self.round
            && shape.kind == Kind::Cylinder
            && self.secondary.is_some()
        {
            projected = Some(Polygon::from_cylinder(
                shape,
                mode == SelectionMode::Convex,
            )?);
        }
        if mode == SelectionMode::Convex
            && let Some(polygon) = &self.polygon
        {
            Polygon::check_hull_work(polygon.len(), polygon.bounds())?;
        }
        self.setup_epoch = self.setup_epoch.wrapping_add(1);
        self.assigned = true;
        // ExtendingCuboidRegionSelector copies even an incomplete corner
        // from a cuboid before normalizing a complete selection.
        if matches!(self.mode, SelectionMode::Cuboid | SelectionMode::Extend)
            && matches!(mode, SelectionMode::Cuboid | SelectionMode::Extend)
        {
            if mode == SelectionMode::Extend
                && let Some((a, b)) = self.primary.zip(self.secondary)
            {
                self.primary = Some(a.min(b));
                self.secondary = Some(a.max(b));
            }
            self.mode = mode;
            return Ok(());
        }
        // An asymmetric adjustment can turn a sphere into an ellipsoid.
        // Re-selecting sphere equalizes the radii again.
        if self.mode == mode && mode != SelectionMode::Round(Kind::Sphere) {
            return Ok(());
        }
        if matches!(
            (self.mode, mode),
            (SelectionMode::Polygon { .. }, SelectionMode::Polygon { .. })
        ) {
            self.mode = mode;
            return Ok(());
        }
        let old = self.selection().ok();
        let previous = self.round;
        self.mode = mode;
        self.clear();
        if mode == SelectionMode::Convex {
            if let Some(selection) = old {
                let mut hull = Hull::default();
                let (a, b) = (selection.bounds.min(), selection.bounds.max());
                let polygon = projected
                    .or(selection.polygon)
                    .unwrap_or_else(|| Polygon::from_box(selection.bounds));
                for &(x, z) in polygon.vertices() {
                    hull.add(Point::new(x, a.y, z));
                    hull.add(Point::new(x, b.y, z));
                }
                self.hull = Some(Arc::new(hull));
                self.primary = Some(polygon.primary());
                self.secondary = Some(b);
            }
        } else if matches!(mode, SelectionMode::Polygon { .. }) {
            if let Some(selection) = old {
                let mut polygon = projected.unwrap_or_else(|| Polygon::from_box(selection.bounds));
                self.primary = Some(polygon.primary());
                polygon.clamp_height(pos);
                self.secondary = Some(polygon.bounds().max());
                self.polygon = Some(polygon);
            }
        } else if let SelectionMode::Round(kind) = mode {
            if let Some(shape) = previous
                && shape.kind != Kind::Cylinder
                && (kind == Kind::Ellipsoid || (kind == Kind::Sphere && old.is_none()))
            {
                let mut next = shape;
                next.kind = kind;
                self.round = Some(next);
            } else if let Some(ref selection) = old {
                self.round = Some(Round::from_bounds(kind, selection.bounds));
            }
            if let Some(shape) = self.round {
                self.primary = Some(shape.primary());
                self.secondary = old.map(|_| shape.bounds().max());
            }
        } else if let Some(selection) = old {
            self.select(CuboidRegion::new(
                selection.bounds.min(),
                selection.bounds.max(),
            ));
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn switch(&mut self, mode: SelectionMode) {
        let pos = fabric::server::commands::Position {
            x: 0.,
            y: 0.,
            z: 0.,
            yaw: 0.,
            pitch: 0.,
            min_y: -64,
            max_y: 319,
        };
        self.convert(mode, pos).unwrap();
    }

    pub fn update(&mut self, secondary: bool, point: Point) -> bool {
        self.assigned = true;
        if self.mode == SelectionMode::Convex {
            if !secondary {
                self.clear();
            }
            let hull = self.hull.get_or_insert_with(Arc::default);
            if !Arc::make_mut(hull).add(point) {
                return false;
            }
            if secondary {
                self.secondary = Some(point);
            } else {
                self.primary = Some(point);
            }
            true
        } else if let SelectionMode::Polygon { extend } = self.mode {
            if secondary {
                if let Some(poly) = &mut self.polygon {
                    if !poly.add(point, extend) {
                        return false;
                    }
                } else {
                    self.polygon = Some(Polygon::start(point));
                }
                self.secondary = Some(point);
            } else {
                if self.primary == Some(point) {
                    return false;
                }
                self.primary = Some(point);
                self.secondary = None;
                self.polygon = Some(Polygon::start(point));
            }
            true
        } else if let SelectionMode::Round(kind) = self.mode {
            if secondary {
                let Some(shape) = self.round.as_mut() else {
                    return false;
                };
                shape.extend(point);
                self.primary = Some(shape.primary());
                self.secondary = Some(point);
            } else {
                if self.primary == Some(point) && self.secondary.is_none() {
                    return false;
                }
                self.primary = Some(point);
                self.secondary = None;
                self.round = Some(Round::new(kind, point));
            }
            true
        } else if self.mode == SelectionMode::Extend {
            let next = if secondary && let Some((first, last)) = self.primary.zip(self.secondary) {
                (first.min(point), last.max(point))
            } else {
                (point, point)
            };
            if self.primary.zip(self.secondary) == Some(next) {
                return false;
            }
            self.select(CuboidRegion::new(next.0, next.1));
            true
        } else if secondary {
            self.secondary.replace(point) != Some(point)
        } else {
            self.primary.replace(point) != Some(point)
        }
    }

    pub fn set(&mut self, secondary: bool, point: Point) -> Result<String> {
        self.assigned = true;
        if secondary && self.mode == SelectionMode::Round(Kind::Cylinder) && self.round.is_none() {
            return Err(Error::message(
                "You must select the center point before setting the radius.",
            ));
        }
        if !self.update(secondary, point) {
            return Err(Error::message("Position already set."));
        }
        let kind = match (self.mode, secondary) {
            (SelectionMode::Convex, false) => {
                return Ok(format!("Started new selection with vertex {point}."));
            }
            (SelectionMode::Convex, true) => {
                return Ok(format!("Added vertex {point} to the selection."));
            }
            (SelectionMode::Polygon { .. }, false) => {
                return Ok(format!("Starting a new polygon at {point}."));
            }
            (SelectionMode::Polygon { .. }, true) => {
                let n = self.polygon.as_ref().map_or(0, Polygon::len);
                return Ok(format!("Added point #{n} at {point}."));
            }
            (SelectionMode::Round(_), _) => {
                return self
                    .round
                    .map(|shape| shape.explain(secondary))
                    .ok_or_else(|| Error::message("Make a region selection first."));
            }
            (SelectionMode::Cuboid, false) => "First position set to",
            (SelectionMode::Cuboid, true) => "Second position set to",
            (SelectionMode::Extend, false) => "Started selection at",
            (SelectionMode::Extend, true) => "Extended selection to encompass",
        };
        let volume = self
            .region()
            .map(|r| format!(" ({})", r.volume()))
            .unwrap_or_default();
        Ok(format!("{kind} {point}{volume}."))
    }
}

#[cfg(test)]
mod tests {
    fn limits() -> fabric::server::commands::Position {
        fabric::server::commands::Position {
            x: 0.,
            y: 0.,
            z: 0.,
            yaw: 0.,
            pitch: 0.,
            min_y: -8,
            max_y: 11,
        }
    }

    #[test]
    fn signed_shift_keeps_whole_spans_and_rejects_a_split_before_mutation() {
        let pos = limits();
        for kind in ["poly", "polyextend", "sphere", "ellipsoid", "cyl"] {
            let mut s = Selector::default();
            s.switch(SelectionMode::parse(kind).unwrap());
            s.update(false, Point::new(31, 2, 32));
            s.update(true, Point::new(34, 4, 33));
            s.update(true, Point::new(29, 1, 34));
            s.update(true, Point::new(28, 2, 30));
            let before = s.selection().unwrap();
            let split = Point::new(i32::MAX - 32, 0, 0);
            assert!(before.check_shift(split).is_err(), "{kind}");
            let revision = s.revision();
            let rejected =
                s.shift_groups(&[[Point::SOUTH, Point::ZERO], [split, Point::ZERO]], pos);
            assert!(
                matches!(rejected,Err(Error::User(reason)) if reason=="Too many blocks in the operation.")
            );
            assert_eq!(s.revision(), revision);
            assert_eq!(s.selection().unwrap().bounds, before.bounds);

            let complete = Point::new(i32::MAX, 0, i32::MAX);
            s.shift(complete, pos).unwrap();
            let after = s.selection().unwrap();
            assert_eq!(after.bounds.size(), before.bounds.size());
            assert_eq!(after.volume(), before.volume());
            assert_eq!(
                after.bounds.min(),
                before.bounds.min().wrapping_add(complete)
            );
            assert_eq!(
                after.bounds.max(),
                before.bounds.max().wrapping_add(complete)
            );
        }
    }

    #[test]
    fn oversized_round_attempts_do_not_commit_earlier_groups() {
        for kind in [Kind::Cylinder, Kind::Sphere, Kind::Ellipsoid] {
            let mut s = Selector::default();
            s.switch(SelectionMode::Round(kind));
            s.update(false, Point::new(31, 2, 32));
            s.update(true, Point::new(34, 4, 33));
            let old = s.selection().unwrap().bounds;
            let revision = s.revision();
            for invalid in [
                Point::new(i32::MAX - 1, 0, 0),
                Point::new(0, i32::MAX - 1, 0),
                Point::new(0, 0, i32::MIN),
            ] {
                assert!(
                    s.resize(
                        &[[Point::SOUTH * 2, Point::ZERO], [invalid, Point::ZERO]],
                        false,
                        limits()
                    )
                    .is_err()
                );
                assert_eq!(s.revision(), revision);
                assert_eq!(s.selection().unwrap().bounds, old);
            }
            s.resize(&[[Point::EAST * 16_777_216, Point::ZERO]], false, limits())
                .unwrap();
            assert!(s.selection().unwrap().bounds.checked_len().is_err());
        }
    }

    #[test]
    fn signed_polygon_endpoints_are_sorted_before_world_clamping() {
        let mut s = Selector::default();
        s.switch(SelectionMode::Polygon { extend: false });
        s.update(false, Point::ZERO);
        s.update(true, Point::new(3, 1, 0));
        s.update(true, Point::new(0, 2, 3));
        s.resize(&[[Point::UP * i32::MAX, Point::ZERO]], false, limits())
            .unwrap();
        let bounds = s.selection().unwrap().bounds;
        assert_eq!((bounds.min().y, bounds.max().y), (-8, 0));
    }

    #[test]
    fn region_visitor_advances_the_shape_specific_axis_first() {
        let mut selector = Selector::default();
        selector.switch(SelectionMode::Polygon { extend: false });
        selector.update(false, Point::ZERO);
        selector.update(true, Point::EAST * 2);
        selector.update(true, Point::UP + Point::SOUTH * 2);
        let selection = selector.selection().unwrap();
        assert_eq!(
            selection.points().take(4).collect::<Vec<_>>(),
            [Point::ZERO, Point::UP, Point::EAST, Point::EAST + Point::UP]
        );
        let bounds = selection.bounds;
        assert_eq!(
            Selection::from(bounds).points().collect::<Vec<_>>(),
            bounds.points().collect::<Vec<_>>()
        );

        let mut selector = Selector::default();
        selector.switch(SelectionMode::Convex);
        selector.update(false, Point::ZERO);
        for p in [Point::EAST * 2, Point::UP * 2, Point::SOUTH * 2] {
            selector.update(true, p);
        }
        let shape = selector.selection().unwrap();
        assert_eq!(
            shape.points().take(4).collect::<Vec<_>>(),
            [Point::ZERO, Point::EAST, Point::EAST * 2, Point::UP]
        );
    }

    #[test]
    fn center_uses_signed_half_up_and_defers_coplanar_vertices() {
        let cuboid = CuboidRegion::new(Point::new(-5, 0, 1), Point::new(-2, 1, 3));
        assert_eq!(
            Selection::from(cuboid).center_blocks(),
            CuboidRegion::new(Point::new(-3, 0, 2), Point::new(-4, 1, 2))
        );
        let mut selector = Selector::default();
        selector.switch(SelectionMode::Convex);
        selector.update(false, Point::ZERO);
        for p in [Point::EAST, Point::SOUTH * 2, Point::new(9, 0, 9)] {
            selector.update(true, p);
        }
        assert_eq!(
            selector.selection().unwrap().center_blocks(),
            CuboidRegion::new(Point::ZERO, Point::SOUTH)
        );
        selector.update(true, Point::new(2, 2, 2));
        assert_eq!(
            selector.selection().unwrap().center_blocks(),
            CuboidRegion::new(Point::new(2, 0, 2), Point::new(2, 0, 3))
        );
    }

    #[test]
    fn round_adjustments_preserve_shape_and_refresh_same_center() {
        let center = Point::new(2, 5, -1);
        for mode in ["sphere", "ellipsoid", "cyl"] {
            let mut selector = Selector::default();
            selector.switch(SelectionMode::parse(mode).unwrap());
            selector.set(false, center).unwrap();
            selector.set(true, center + Point::EAST * 3).unwrap();
            let old = selector.selection().unwrap();
            let start = selector.revision();
            let error = selector
                .resize(&[[Point::EAST, Point::ZERO]], false, limits())
                .unwrap_err();
            let expected = if mode == "cyl" {
                "Cylinders changes must be even for each horizontal dimension."
            } else {
                "Ellipsoid changes must be even for each dimension."
            };
            assert!(matches!(error, Error::User(message) if message == expected));
            assert_eq!(start, selector.revision());
            let delta = selector
                .resize(&[[Point::EAST, -Point::EAST]], false, limits())
                .unwrap();
            let result = selector.selection().unwrap();
            assert_eq!(delta, result.volume() - old.volume());
            assert!(!old.contains(center + Point::EAST * 4));
            assert!(result.contains(center + Point::EAST * 4));
            assert!(selector.region().is_err());
            assert_eq!(selector.primary, Some(center));
            let events = selector.events(4, Some(start));
            assert_eq!(events.len(), 2);
            assert!(!events[0].starts_with("s|"));
            selector
                .resize(&[[Point::EAST * 2, Point::ZERO]], false, limits())
                .unwrap();
            assert_eq!(selector.primary, Some(center + Point::EAST));
            selector
                .resize(&[[Point::EAST * 10, -Point::EAST * 10]], true, limits())
                .unwrap();
            assert_eq!(selector.selection().unwrap().round.unwrap().radius().x, 1);
        }
    }

    #[test]
    fn odd_later_round_group_commits_only_the_valid_prefix_to_the_selector() {
        for name in ["sphere", "ellipsoid", "cyl"] {
            for contract in [true, false] {
                let mut s = Selector::default();
                s.switch(SelectionMode::parse(name).unwrap());
                s.update(false, Point::new(1, 10, 3));
                s.update(true, Point::new(6, 20, 8));
                let first = if name == "cyl" {
                    Point::UP
                } else {
                    Point::EAST * 2
                };
                let mut expected = s.clone();
                expected
                    .resize(&[[first, Point::ZERO]], contract, limits())
                    .unwrap();
                let before = s.revision();
                let changes = [
                    [first, Point::ZERO],
                    [Point::SOUTH, Point::ZERO],
                    [Point::EAST * 4, Point::ZERO],
                ];
                assert!(s.resize(&changes, contract, limits()).is_err());
                assert_ne!(s.revision(), before);
                assert_eq!(s.revision(), expected.revision());
                assert_eq!(s.primary, s.placement_primary());
                assert_eq!(
                    s.selection().unwrap().bounds,
                    expected.selection().unwrap().bounds
                );
                assert_eq!(s.events(4, None), expected.events(4, None));
            }
        }
    }

    #[test]
    fn polygon_caps_height_only_after_a_complete_operation() {
        let mut selector = Selector::default();
        selector.select(CuboidRegion::new(Point::new(2, 7, 2), Point::new(1, 5, 1)));
        selector.switch(SelectionMode::parse("poly").unwrap());
        let before = selector.revision();
        let up = [Point::UP, Point::ZERO];
        let east = [Point::EAST, Point::ZERO];
        let error = selector.resize(&[up, east], false, limits()).unwrap_err();
        assert!(
            matches!(error,Error::User(message) if message=="Polygons can only be expanded vertically.")
        );
        assert_eq!(selector.revision(), before);
        assert_eq!(selector.selection().unwrap().bounds.max().y, 8);
        let all = Point::new(3, 3, 3);
        let error = selector.resize(&[[all, -all]], true, limits()).unwrap_err();
        assert!(
            matches!(error,Error::User(message) if message=="Polygons can only be contracted vertically.")
        );
        let interrupted = selector.selection().unwrap();
        assert_eq!(interrupted.reported_size(), Point::new(2, -2, 2));
        assert_eq!(interrupted.volume(), -8);
        assert!(!interrupted.contains(Point::new(1, 7, 2)));
        selector.shift(Point::UP * 8, limits()).unwrap();
        assert_eq!(selector.primary, Some(Point::new(1, 11, 1)));
        assert_eq!(selector.selection().unwrap().volume(), 4);
        let dy = Point::UP * 19;
        selector.resize(&[[dy, -dy]], false, limits()).unwrap();
        assert_eq!(selector.selection().unwrap().volume(), 80);
        assert_eq!(selector.events(4, Some(before))[0], "s|polygon2d");
    }

    #[test]
    fn unsupported_convex_changes_leave_the_selection_intact() {
        let mut selector = Selector::default();
        let change = [[Point::EAST, Point::ZERO]];
        assert!(
            matches!(selector.resize(&change,false,limits()),Err(Error::User(message)) if message=="Make a region selection first.")
        );
        selector.select(CuboidRegion::new(Point::ZERO, Point::new(3, 4, 5)));
        selector.switch(SelectionMode::Convex);
        let start = selector.revision();
        for (contract, action) in [(false, "expand"), (true, "contract")] {
            let error = selector.resize(&change, contract, limits()).unwrap_err();
            assert!(
                matches!(error,Error::User(message) if message==format!("Cannot {action} a convex polyhedral region."))
            );
            assert_eq!(start, selector.revision());
        }
    }

    #[test]
    fn switching_selector_keeps_partial_positions_and_restores_sphere_radii() {
        let a = Point::new(2, 4, -2);
        let mut selector = Selector::default();
        selector.set(false, a).unwrap();
        selector.switch(SelectionMode::Extend);
        assert_eq!(selector.primary, Some(a));
        assert!(selector.selection().is_err());
        selector.switch(SelectionMode::Round(Kind::Ellipsoid));
        selector.set(false, a).unwrap();
        selector.switch(SelectionMode::Round(Kind::Sphere));
        assert_eq!(selector.primary, Some(a));
        assert!(selector.selection().is_err());
        selector.set(true, a + Point::EAST * 3).unwrap();
        selector
            .resize(&[[Point::EAST * 2, Point::ZERO]], false, limits())
            .unwrap();
        assert_eq!(selector.round.unwrap().radius(), Point::new(4, 3, 3));
        selector.switch(SelectionMode::Round(Kind::Sphere));
        assert_eq!(selector.primary, Some(a + Point::EAST));
        assert_eq!(selector.round.unwrap().radius(), Point::new(4, 4, 4));
    }

    #[test]
    fn polygon_to_convex_uses_first_vertex_at_lower_height() {
        let mut selector = Selector::default();
        selector.switch(SelectionMode::Polygon { extend: false });
        selector.set(false, Point::new(2, 4, -2)).unwrap();
        selector.set(true, Point::new(-2, 1, 1)).unwrap();
        selector.set(true, Point::new(-3, 5, -1)).unwrap();
        selector.switch(SelectionMode::Convex);
        assert_eq!(selector.placement_primary(), Some(Point::new(2, 1, -2)));
        assert_eq!(
            selector.selection().unwrap().bounds.min(),
            Point::new(-3, 1, -2)
        );
    }

    #[test]
    fn cylinder_conversion_keeps_order_without_clipping_to_cui_budget() {
        let mut selector = Selector::default();
        selector.switch(SelectionMode::Round(Kind::Cylinder));
        selector.set(false, Point::new(-13, -1, 16)).unwrap();
        selector.set(true, Point::new(243, 4, 272)).unwrap();
        let mut convex = selector.clone();
        selector
            .convert(SelectionMode::Polygon { extend: false }, limits())
            .unwrap();
        let selection = selector.selection().unwrap();
        assert_eq!(selection.polygon_count(), Some(1140));
        assert_eq!(selection.bounds.min(), Point::new(-270, -1, -241));
        assert_eq!(selection.bounds.max(), Point::new(243, 4, 272));
        assert_eq!(selector.primary, Some(Point::new(243, -1, 16)));
        assert_eq!(selection.volume(), 1_243_848);
        assert!(!selection.contains(selection.bounds.min()));
        convex.convert(SelectionMode::Convex, limits()).unwrap();
        let hull = convex.selection().unwrap();
        assert_eq!(hull.hull_counts().unwrap().0, 2280);
        assert_eq!(hull.volume(), 1_585_176);
    }

    #[test]
    fn cost_or_coordinate_failures_leave_the_prior_shape_unchanged() {
        let polygon = SelectionMode::Polygon { extend: false };
        for radius in [300, 2048, i32::MAX] {
            let mut selector = Selector::default();
            selector.switch(SelectionMode::Round(Kind::Cylinder));
            selector.set(false, Point::ZERO).unwrap();
            selector.set(true, Point::new(radius, 2, radius)).unwrap();
            let before = selector.revision();
            assert!(selector.convert(SelectionMode::Convex, limits()).is_err());
            assert_eq!(selector.revision(), before);
            if radius == 300 {
                selector.convert(polygon, limits()).unwrap();
                let before = selector.revision();
                assert!(selector.convert(SelectionMode::Convex, limits()).is_err());
                assert_eq!(selector.revision(), before);
            } else {
                assert!(selector.convert(polygon, limits()).is_err());
                assert_eq!(selector.revision(), before);
            }
        }
        let mut edge = Selector::default();
        edge.switch(SelectionMode::Round(Kind::Cylinder));
        edge.set(false, Point::new(i32::MIN, 0, 0)).unwrap();
        edge.set(true, Point::new(i32::MIN + 2, 2, 2)).unwrap();
        let before = edge.revision();
        assert!(edge.convert(polygon, limits()).is_err());
        assert_eq!(edge.revision(), before);
    }

    #[test]
    fn flat_layers_keep_cylinder_footprints_and_box_spheres() {
        for mode in ["sphere", "cyl"] {
            let mut selector = Selector::default();
            selector.switch(SelectionMode::parse(mode).unwrap());
            selector.set(false, Point::ZERO).unwrap();
            selector.set(true, Point::new(5, 0, 5)).unwrap();
            let selection = selector.selection().unwrap();
            assert!(selection.covers_column(Point::UP * 100));
            assert_eq!(
                selection.covers_column(selection.bounds.max()),
                mode == "sphere"
            );
            assert!(!selection.covers_column(selection.bounds.max() + Point::EAST));
        }
    }

    #[test]
    fn first_convex_iteration_and_replay_keep_rows_aligned() {
        let mut selector = Selector::default();
        selector.switch(SelectionMode::Convex);
        let origin = Point::new(29, 159, 29);
        for (i, p) in [
            origin,
            origin + Point::EAST * 4,
            origin + Point::SOUTH * 4,
            origin + Point::UP * 4,
        ]
        .into_iter()
        .enumerate()
        {
            selector.set(i != 0, p).unwrap();
        }
        let first = selector.selection().unwrap();
        let visit = first.points().collect::<Vec<_>>();
        assert_eq!(visit.len(), 24);
        assert!(!visit.contains(&(origin + Point::UP)));
        assert!(first.points().eq(visit));
        let second = selector.selection().unwrap();
        assert_eq!(second.points().count(), 34);
        assert!(second.points().any(|p| p == origin + Point::UP));
    }

    #[test]
    fn shifting_keeps_shape_membership_without_moving_the_clipboard() {
        let delta = Point::new(-7, 3, 11);
        for mode in ["sphere", "ellipsoid", "cyl", "poly", "polyextend", "convex"] {
            let mut selector = Selector::default();
            selector.switch(SelectionMode::parse(mode).unwrap());
            for (i, point) in [
                Point::ZERO,
                Point::EAST * 3,
                Point::SOUTH * 3,
                Point::UP * 3 + Point::EAST + Point::SOUTH,
            ]
            .into_iter()
            .enumerate()
            {
                selector.set(i > 0, point).unwrap();
            }
            let copied = selector.selection().unwrap();
            selector.shift_shape(delta);
            let shifted = selector.selection().unwrap();
            assert_eq!(shifted.bounds, copied.bounds.translate(delta), "{mode}");
            assert_eq!(copied.volume(), shifted.volume(), "{mode}");
            if mode == "convex" {
                // WorldEdit rebuilds each face from its translated vertices.
                // Rounding in the normalized dot product excludes (2,0,1)
                // after this shift. Compare both complete 4x4x4 sections.
                let membership = |shape: &Selection| {
                    shape
                        .bounds
                        .points()
                        .enumerate()
                        .fold(0u64, |bits, (i, p)| {
                            bits | (u64::from(shape.contains(p)) << i)
                        })
                };
                assert_eq!(membership(&copied), 0x0020_0020_0020_137f);
                assert_eq!(membership(&shifted), 0x0020_0020_0020_133f);
                continue;
            }
            for p in copied.bounds.points() {
                assert_eq!(
                    copied.contains(p),
                    shifted.contains(p + delta),
                    "{mode} {p}"
                );
            }
        }
    }

    use super::*;
    #[test]
    fn selections_keep_order_and_report_inclusive_volume() {
        let mut selector = Selector::default();
        assert!(selector.region().is_err());
        let point = Point::new(3, 2, 1);
        assert_eq!(
            selector.set(true, point).unwrap(),
            "Second position set to (3, 2, 1)."
        );
        assert!(selector.set(true, point).is_err());
        assert_eq!(
            selector.set(false, Point::ZERO).unwrap(),
            "First position set to (0, 0, 0) (24)."
        );
    }
}
