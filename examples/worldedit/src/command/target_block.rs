// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Fixed-step sight traces from WorldEdit's TargetBlock. Search one chunk
//! at a time so an early hit never loads chunks behind the target.
use super::Call;
use crate::{Result, math::BlockVector3 as Point};
use fabric::server::{blocks::StateId, commands::Position};

const STEP: f64 = 0.2;
const EYE_HEIGHT: f64 = 1.65;

struct Sight {
    current: [f64; 3],
    step: [f64; 3],
    distance: f64,
    range: f64,
}

impl Sight {
    fn new(position: Position, range: u32) -> Self {
        let yaw = ((f64::from(position.yaw) + 90.) % 360.).to_radians();
        let pitch = -f64::from(position.pitch).to_radians();
        let horizontal = STEP * pitch.cos();
        Self {
            current: [position.x, position.y + EYE_HEIGHT, position.z],
            step: [
                horizontal * yaw.cos(),
                STEP * pitch.sin(),
                horizontal * yaw.sin(),
            ],
            distance: 0.,
            range: f64::from(range),
        }
    }

    fn point(&self) -> Point {
        let [x, y, z] = self.current.map(|v| v.floor() as i32);
        Point::new(x, y, z)
    }
}

impl Iterator for Sight {
    type Item = Point;

    fn next(&mut self) -> Option<Point> {
        let previous = self.point();
        loop {
            self.distance += STEP;
            if self.distance > self.range {
                return None;
            }
            for (coord, change) in self.current.iter_mut().zip(self.step) {
                *coord += change;
            }
            let next = self.point();
            if next != previous {
                return Some(next);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Target {
    Existing,
    Solid,
    BeyondWall,
}

impl Target {
    fn reached(self, wall: &mut bool, solid: bool, air: bool) -> bool {
        match self {
            Self::Existing => !air,
            Self::Solid => solid,
            Self::BeyondWall => {
                *wall |= solid;
                *wall && !solid
            }
        }
    }
}

fn chunk(point: Point) -> (i32, i32) {
    (point.x >> 4, point.z >> 4)
}

fn sight_cells(position: Position, target: Target, range: u32) -> impl Iterator<Item = Point> {
    let trace = Sight::new(position, range);
    let vertical = trace.step[1];
    let start = (target == Target::BeyondWall).then(|| trace.point());
    // Retain the first out-of-height cell. It is air and can end /thru
    // immediately after a solid block at the build limit. A straight line
    // leaving the world cannot encounter a further solid cell.
    start.into_iter().chain(trace).scan(false, move |left, p| {
        if *left {
            return None;
        }
        *left =
            (p.y > position.max_y && vertical >= 0.0) || (p.y < position.min_y && vertical <= 0.0);
        Some(p)
    })
}

pub(super) fn trace(call: &mut Call, target: Target, range: u32) -> Result<Option<Point>> {
    trace_to(call, target, range, None, false)
}

pub(super) fn brush_target(
    call: &mut Call,
    range: u32,
    mask: Option<&mut crate::function::Mask>,
) -> Result<Option<Point>> {
    trace_to(call, Target::Existing, range, mask, true)
}

pub(super) fn trace_to(
    call: &mut Call,
    target: Target,
    range: u32,
    mut mask: Option<&mut crate::function::Mask>,
    return_last: bool,
) -> Result<Option<Point>> {
    let mut last = None;
    let mut points = sight_cells(call.pos, target, range).peekable();
    let mut wall = false;
    let mut coords = Vec::with_capacity(32);
    let mut states = Vec::with_capacity(32);
    while let Some(first) = points.peek().copied() {
        coords.clear();
        while coords.len() < 1024
            && let Some(p) = points.next_if(|&p| chunk(p) == chunk(first))
        {
            coords.push([p.x, p.y, p.z]);
        }
        states.resize(coords.len(), -1);
        call.source.snapshot_points_into(&coords, &mut states)?;
        for (&[x, y, z], &raw) in coords.iter().zip(&states) {
            let point = Point::new(x, y, z);
            if (return_last || mask.is_some()) && (y < call.pos.min_y || y > call.pos.max_y) {
                return Ok(None);
            }
            if return_last {
                last = Some(point);
            }
            if let Some(stop) = mask.as_deref_mut() {
                if let Some(id) = StateId::from_raw(raw)
                    && stop.test(&mut call.state.blocks, call.source, id)?
                {
                    return Ok(Some(point));
                }
                continue;
            }
            let (solid, air) = if let Some(id) = StateId::from_raw(raw) {
                let traits = call.state.blocks.info(call.source, id)?.traits;
                (traits.legacy_solid, traits.air)
            } else {
                (false, true)
            };
            if target.reached(&mut wall, solid, air) {
                return Ok(Some(Point::new(x, y, z)));
            }
        }
    }
    Ok(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player() -> Position {
        Position {
            x: -0.5,
            y: 62.,
            z: 15.5,
            yaw: 0.,
            pitch: 0.,
            min_y: -64,
            max_y: 319,
        }
    }

    #[test]
    fn view_height_and_stepping_skip_the_start_and_duplicate_voxels() {
        let trace = Sight::new(player(), 3);
        assert_eq!(trace.point(), Point::new(-1, 63, 15));
        assert_eq!(
            trace.collect::<Vec<_>>(),
            [
                Point::new(-1, 63, 16),
                Point::new(-1, 63, 17),
                Point::new(-1, 63, 18)
            ]
        );
        let down = Position {
            pitch: 90.,
            ..player()
        };
        assert_eq!(Sight::new(down, 4).next(), Some(Point::new(-1, 62, 15)));
        assert_eq!(Sight::new(player(), 0).next(), None);
    }

    #[test]
    fn thru_reaches_air_above_and_below_the_build_limits() {
        for (y, pitch, expected) in [(317.5, -90., [319, 320]), (-65.5, 90., [-64, -65])] {
            let view = Position {
                y,
                pitch,
                ..player()
            };
            let seen: Vec<_> = sight_cells(view, Target::BeyondWall, 50)
                .map(|p| p.y)
                .collect();
            assert_eq!(seen, expected);
            let mut wall = false;
            let hits = seen
                .into_iter()
                .map(|y| {
                    let outside = !(view.min_y..=view.max_y).contains(&y);
                    Target::BeyondWall.reached(&mut wall, !outside, outside)
                })
                .collect::<Vec<_>>();
            assert_eq!(hits, [false, true]);
        }
        // A player flying down from above can still enter the world.
        let view = Position {
            y: 320.,
            pitch: 90.,
            ..player()
        };
        assert!(sight_cells(view, Target::Solid, 6).any(|p| p.y == 319));
    }

    #[test]
    fn thru_needs_a_wall_followed_by_an_open_block() {
        let mut wall = false;
        let hit = [false, false, true, true, false]
            .map(|solid| Target::BeyondWall.reached(&mut wall, solid, !solid));
        assert_eq!(hit, [false, false, false, false, true]);
        assert!(Target::Existing.reached(&mut wall, false, false));
        assert!(!Target::Solid.reached(&mut wall, false, false));
    }
}
