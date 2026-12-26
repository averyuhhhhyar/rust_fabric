// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! A selector keeps the player's original corner order. Bounds and snapshots
//! are normalized only when an operation needs them.
mod cuboid_region;
pub mod polygonal_2d;

pub(crate) use cuboid_region::CuboidRegion;

use crate::{Error, Result, math::BlockVector3 as Point};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum SelectionMode {
    #[default]
    Cuboid,
    Extend,
}

impl SelectionMode {
    pub fn parse(key: &str) -> Option<Self> {
        match key.to_ascii_lowercase().as_str() {
            "cuboid" => Some(Self::Cuboid),
            "extend" => Some(Self::Extend),
            _ => None,
        }
    }

    pub const fn message(self) -> &'static str {
        match self {
            Self::Cuboid => "Cuboid: left click for point 1, right click for point 2",
            Self::Extend => "Cuboid: left click for a starting point, right click to extend",
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Selector {
    mode: SelectionMode,
    pub primary: Option<Point>,
    pub secondary: Option<Point>,
}

impl Selector {
    pub fn region(self) -> Result<CuboidRegion> {
        let (a, b) = self
            .primary
            .zip(self.secondary)
            .ok_or_else(|| Error::message("Make a region selection first."))?;
        Ok(CuboidRegion::new(a, b))
    }

    pub fn select(&mut self, region: CuboidRegion) {
        self.primary = Some(region.pos1);
        self.secondary = Some(region.pos2);
    }

    pub fn clear(&mut self) {
        self.primary = None;
        self.secondary = None;
    }

    pub fn switch(&mut self, mode: SelectionMode) {
        self.mode = mode;
        if mode == SelectionMode::Extend
            && let Ok(region) = self.region()
        {
            self.select(CuboidRegion::new(region.min(), region.max()));
        }
    }

    pub fn update(&mut self, secondary: bool, point: Point) -> bool {
        if self.mode == SelectionMode::Extend {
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
        if !self.update(secondary, point) {
            return Err(Error::message("Position already set."));
        }
        let kind = match (self.mode, secondary) {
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
