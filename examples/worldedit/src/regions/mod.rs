// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! A selector keeps the player's original corner order. Bounds and snapshots
//! are normalized only when an operation needs them.
mod cuboid_region;
pub(crate) mod round;
use round::{Kind, Round};

/// The dense storage layout remains cuboidal, even for curved selections.
/// Check membership before consuming a pattern or emitting a mutation.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Selection {
    pub bounds: CuboidRegion,
    pub round: Option<Round>,
}

impl Selection {
    pub fn contains(self, point: Point) -> bool {
        self.round.map_or_else(
            || self.bounds.contains(point),
            |shape| shape.contains(point),
        )
    }
    pub fn volume(self) -> u64 {
        self.round
            .map_or_else(|| self.bounds.volume(), Round::volume)
    }
}
impl From<CuboidRegion> for Selection {
    fn from(bounds: CuboidRegion) -> Self {
        Self {
            bounds,
            round: None,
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
}

impl SelectionMode {
    pub fn parse(key: &str) -> Option<Self> {
        match key.to_ascii_lowercase().as_str() {
            "cuboid" => Some(Self::Cuboid),
            "extend" => Some(Self::Extend),
            "ellipsoid" => Some(Self::Round(Kind::Ellipsoid)),
            "cyl" => Some(Self::Round(Kind::Cylinder)),
            "sphere" => Some(Self::Round(Kind::Sphere)),
            _ => None,
        }
    }

    pub const fn message(self) -> &'static str {
        match self {
            Self::Round(kind) => kind.message(),
            Self::Cuboid => "Cuboid: left click for point 1, right click for point 2",
            Self::Extend => "Cuboid: left click for a starting point, right click to extend",
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Selector {
    mode: SelectionMode,
    round: Option<Round>,
    pub primary: Option<Point>,
    pub secondary: Option<Point>,
}

impl Selector {
    pub fn region(self) -> Result<CuboidRegion> {
        let selection = self.selection()?;
        if selection.round.is_some() {
            return Err(Error::message("A cuboid selection is required."));
        }
        Ok(selection.bounds)
    }

    pub fn selection(self) -> Result<Selection> {
        let (a, b) = self
            .primary
            .zip(self.secondary)
            .ok_or_else(|| Error::message("Make a region selection first."))?;
        Ok(Selection {
            bounds: self
                .round
                .map_or_else(|| CuboidRegion::new(a, b), Round::bounds),
            round: self.round,
        })
    }

    pub fn select(&mut self, region: CuboidRegion) {
        if self.round.is_some() || matches!(self.mode, SelectionMode::Round(_)) {
            self.mode = SelectionMode::Cuboid;
            self.round = None;
        }
        self.primary = Some(region.pos1);
        self.secondary = Some(region.pos2);
    }

    pub fn clear(&mut self) {
        self.round = None;
        self.primary = None;
        self.secondary = None;
    }

    pub fn switch(&mut self, mode: SelectionMode) {
        if self.mode == mode {
            return;
        }
        let old = self.selection().ok();
        let previous = self.round;
        self.mode = mode;
        self.clear();
        if let SelectionMode::Round(kind) = mode {
            if let Some(shape) = previous
                && shape.kind != Kind::Cylinder
                && kind == Kind::Ellipsoid
            {
                let mut next = shape;
                next.kind = kind;
                self.round = Some(next);
            } else if let Some(selection) = old {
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
    }

    pub fn update(&mut self, secondary: bool, point: Point) -> bool {
        if let SelectionMode::Round(kind) = self.mode {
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
        if secondary && self.mode == SelectionMode::Round(Kind::Cylinder) && self.round.is_none() {
            return Err(Error::message(
                "You must select the center point before setting the radius.",
            ));
        }
        if !self.update(secondary, point) {
            return Err(Error::message("Position already set."));
        }
        let kind = match (self.mode, secondary) {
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
