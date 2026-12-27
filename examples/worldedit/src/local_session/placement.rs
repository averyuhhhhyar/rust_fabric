// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Placement and PlacementType from WorldEdit's session package.
use super::LocalSession;
use crate::math::BlockVector3 as Point;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlacementType {
    World,
    #[default]
    Player,
    /// Resolve once when the command runs, then store World plus the fixed offset.
    Here,
    Pos1,
    Min,
    Max,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Placement {
    pub kind: PlacementType,
    pub offset: Point,
}

impl Placement {
    /// Resolve a placement for a pair of cuboid corners. Sessions use
    /// the active selector's own primary position and region extrema.
    pub fn position(
        self,
        primary: Option<Point>,
        secondary: Option<Point>,
        player: Option<Point>,
    ) -> Option<Point> {
        self.position_with(
            player,
            || primary,
            || {
                let (a, b) = primary.zip(secondary)?;
                Some((a.min(b), a.max(b)))
            },
        )
    }

    fn position_with(
        self,
        player: Option<Point>,
        primary: impl FnOnce() -> Option<Point>,
        corners: impl FnOnce() -> Option<(Point, Point)>,
    ) -> Option<Point> {
        let base = match self.kind {
            PlacementType::World => Point::ZERO,
            PlacementType::Player => player?,
            PlacementType::Pos1 => primary()?,
            PlacementType::Min => corners()?.0,
            PlacementType::Max => corners()?.1,
            PlacementType::Here => return None,
        };
        Some(base.wrapping_add(self.offset))
    }

    pub(crate) fn resolve(self, player: Option<Point>) -> Option<Self> {
        match self.kind {
            PlacementType::Here => Some(Self {
                kind: PlacementType::World,
                offset: player?.wrapping_add(self.offset),
            }),
            PlacementType::Player if player.is_none() => None,
            _ => Some(self),
        }
    }

    pub(crate) fn info(self) -> String {
        let location = match self.kind {
            PlacementType::Player => "the block you stand in",
            PlacementType::Pos1 => "pos #1",
            PlacementType::Min => "the minimum of the current selection",
            PlacementType::Max => "the maximum of the current selection",
            PlacementType::World if self.offset != Point::ZERO => {
                return format!("Now placing at {}.", self.offset);
            }
            PlacementType::World => "world origin",
            PlacementType::Here => "the current position",
        };
        if self.offset == Point::ZERO {
            format!("Now placing at {location}.")
        } else {
            format!(
                "Now placing at an offset of {} from {location}.",
                self.offset
            )
        }
    }
}

impl LocalSession {
    pub const fn placement(&self) -> Placement {
        self.placement
    }

    pub fn set_placement(&mut self, placement: Placement) {
        self.placement = placement;
    }

    pub fn set_place_at_pos1(&mut self, enabled: bool) {
        self.placement = Placement {
            kind: if enabled {
                PlacementType::Pos1
            } else {
                PlacementType::Player
            },
            offset: Point::ZERO,
        };
    }

    pub fn is_place_at_pos1(&self) -> bool {
        self.placement.kind == PlacementType::Pos1
    }

    pub fn toggle_placement_position(&mut self) -> bool {
        self.set_place_at_pos1(!self.is_place_at_pos1());
        self.is_place_at_pos1()
    }

    pub fn select_primary(&mut self, point: Point) -> bool {
        self.selector.assigned = true;
        self.selector.primary.replace(point) != Some(point)
    }

    pub fn select_secondary(&mut self, point: Point) -> bool {
        self.selector.assigned = true;
        self.selector.secondary.replace(point) != Some(point)
    }

    pub fn placement_position(&self, player: Option<Point>) -> Option<Point> {
        self.placement.position_with(
            player,
            || self.selector.placement_primary(),
            || self.selector.placement_corners(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placement_uses_the_full_region_and_distinguishes_primary_from_minimum() {
        use crate::regions::SelectionMode;
        let mut session = LocalSession::default();
        let center = Point::new(32, 160, 32);
        for (mode, minimum, maximum) in [
            ("cyl", Point::new(28, 158, 28), Point::new(36, 163, 36)),
            (
                "ellipsoid",
                Point::new(28, 157, 28),
                Point::new(36, 163, 36),
            ),
            ("poly", Point::new(28, 158, 31), Point::new(35, 163, 36)),
            ("convex", Point::new(28, 158, 31), Point::new(35, 163, 36)),
        ] {
            session.selector.switch(SelectionMode::parse(mode).unwrap());
            session.selector.clear();
            session.selector.set(false, center).unwrap();
            session.set_place_at_pos1(true);
            assert_eq!(
                session.placement_position(None),
                (mode != "cyl").then_some(center)
            );
            session.selector.set(true, Point::new(35, 163, 31)).unwrap();
            session.set_placement(Placement {
                kind: PlacementType::Min,
                offset: Point::UP,
            });
            if matches!(mode, "poly" | "convex") {
                assert_eq!(session.placement_position(None), None);
            }
            session.selector.set(true, Point::new(28, 158, 32)).unwrap();
            session.selector.set(true, Point::new(33, 159, 36)).unwrap();
            assert_eq!(
                session.placement_position(None),
                Some(minimum + Point::UP),
                "{mode}"
            );
            session.set_placement(Placement {
                kind: PlacementType::Max,
                offset: Point::EAST,
            });
            assert_eq!(
                session.placement_position(None),
                Some(maximum + Point::EAST),
                "{mode}"
            );
            session.set_place_at_pos1(true);
            assert_eq!(session.placement_position(None), Some(center));
        }
    }

    #[test]
    fn sphere_placement_tracks_the_current_radius() {
        let mut session = LocalSession::default();
        session
            .selector
            .switch(crate::regions::SelectionMode::parse("sphere").unwrap());
        session.set_place_at_pos1(true);
        assert_eq!(session.placement_position(None), Some(Point::ZERO));
        let center = Point::new(32, 160, 32);
        session.selector.set(false, center).unwrap();
        session.set_placement(Placement {
            kind: PlacementType::Min,
            offset: Point::ZERO,
        });
        assert_eq!(session.placement_position(None), None);
        session.selector.set(true, Point::new(35, 163, 31)).unwrap();
        assert_eq!(
            session.placement_position(None),
            Some(Point::new(27, 155, 27))
        );
        session.selector.set(true, center + Point::UP).unwrap();
        assert_eq!(
            session.placement_position(None),
            Some(Point::new(31, 159, 31))
        );
    }

    #[test]
    fn pos1_does_not_need_the_second_corner_but_min_and_max_do() {
        let mut session = LocalSession::default();
        assert_eq!(session.placement_position(Some(Point::UP)), Some(Point::UP));
        assert!(session.toggle_placement_position());
        assert_eq!(session.placement_position(Some(Point::UP)), None);
        let primary = Point::new(17, -4, 29);
        let secondary = Point::new(-14, 8, 32);
        assert!(session.select_primary(primary));
        assert!(!session.select_primary(primary));
        assert_eq!(session.placement_position(None), Some(primary));
        session.set_placement(Placement {
            kind: PlacementType::Min,
            offset: Point::UP,
        });
        assert_eq!(session.placement_position(None), None);
        assert!(session.select_secondary(secondary));
        assert_eq!(
            session.placement_position(None),
            Some(Point::new(-14, -3, 29))
        );
        session.set_placement(Placement {
            kind: PlacementType::Max,
            offset: Point::EAST,
        });
        assert_eq!(
            session.placement_position(None),
            Some(Point::new(18, 8, 32))
        );
        assert!(session.toggle_placement_position());
        assert_eq!(session.placement_position(None), Some(primary));
        assert!(!session.toggle_placement_position());
        assert_eq!(session.placement(), Placement::default());
    }

    #[test]
    fn world_and_here_offsets_follow_java_signed_multiplication_and_addition() {
        let extreme = Point::new(i32::MAX, i32::MIN, 0);
        assert_eq!(extreme.wrapping_mul(2), Point::new(-2, 0, 0));
        let request = Placement {
            kind: PlacementType::Here,
            offset: Point::new(1, 1, 1).wrapping_mul(i32::MAX),
        };
        let placement = request.resolve(Some(Point::new(32, 160, 32))).unwrap();
        assert_eq!(
            placement.info(),
            "Now placing at (-2147483617, -2147483489, -2147483617)."
        );
    }

    #[test]
    fn here_is_fixed_once_and_needs_a_player() {
        let request = Placement {
            kind: PlacementType::Here,
            offset: Point::UP,
        };
        assert!(request.resolve(None).is_none());
        let placement = request.resolve(Some(Point::EAST)).unwrap();
        assert_eq!(placement.kind, PlacementType::World);
        assert_eq!(
            placement.position(None, None, Some(Point::ZERO)),
            Some(Point::EAST + Point::UP)
        );
        assert_eq!(placement.info(), "Now placing at (1, 1, 0).");
    }
}
