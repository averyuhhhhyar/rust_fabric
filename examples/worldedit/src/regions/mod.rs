// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! A selector keeps the player's original corner order. Bounds and snapshots
//! are normalized only when an operation needs them.
mod cuboid_region;
pub mod polygonal_2d;

pub(crate) use cuboid_region::CuboidRegion;

use crate::{Error, Result, math::BlockVector3 as Point};

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Selector {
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

    pub fn set(&mut self, secondary: bool, point: Point) -> Result<String> {
        let (kind, target) = if secondary {
            ("Second", &mut self.secondary)
        } else {
            ("First", &mut self.primary)
        };
        if *target == Some(point) {
            return Err(Error::message("Position already set."));
        }
        *target = Some(point);
        let volume = self
            .region()
            .map(|r| format!(" ({})", r.volume()))
            .unwrap_or_default();
        Ok(format!("{kind} position set to {point}{volume}."))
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
