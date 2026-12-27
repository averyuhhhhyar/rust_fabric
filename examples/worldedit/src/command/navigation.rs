// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! NavigationCommands and AbstractPlayerActor movement. Column queries
//! preserve the world's inclusive height and batch all reads for one X/Z.
mod actor;

use super::{
    Arguments, Call,
    target_block::{Target, trace},
    tool::player,
};
use crate::{Error, Result, function::split_state, math::BlockVector3 as Point};
use fabric::server::blocks::{Edits, StateId, Volume};

// Java actors permit reentrant callbacks at every height. Commands can
// snapshot whole columns, but both forms use the same inclusive endpoints.
fn headroom(begin: i32, max_y: i32, height: i32) -> i32 {
    max_y.min(begin.wrapping_add(height)).wrapping_add(2)
}

fn ground_floor(begin: i32, min_y: i32, height: i32) -> i32 {
    min_y.min(begin.wrapping_sub(height)).wrapping_add(2)
}

fn ceiling_feet(top: i32, initial: i32, clearance: i32) -> Option<i32> {
    let floor = top.wrapping_sub(3).wrapping_sub(clearance);
    (floor > initial).then_some(floor.wrapping_add(1))
}

const NO_UP: &str = "No free spot above you found.";
const NO_DOWN: &str = "No free spot below you found.";
const NO_THRU: &str = "No free spot ahead of you found.";
const NO_JUMP: &str = "No block in sight (or too far away)!";

#[derive(Clone, Copy)]
struct Material {
    air: bool,
    solid: bool,
    harmful: bool,
}

const AIR: Material = Material {
    air: true,
    solid: false,
    harmful: false,
};

struct Column {
    min_y: i32,
    values: Vec<Material>,
}

impl Column {
    fn read(call: &mut Call, point: Point, start: i32, end: i32) -> Result<Self> {
        let min_y = start.max(call.pos.min_y);
        let max_y = end.min(call.pos.max_y);
        if max_y < min_y {
            return Ok(Self {
                min_y,
                values: Vec::new(),
            });
        }
        let volume = Volume {
            min: Point::new(point.x, min_y, point.z).into(),
            max: Point::new(point.x, max_y, point.z).into(),
        };
        let mut words = vec![-1; (max_y - min_y + 1) as usize];
        call.source.snapshot_into(volume, &mut words)?;
        let mut values = Vec::with_capacity(words.len());
        for id in words {
            let state =
                StateId::from_raw(id).ok_or_else(|| Error::message("Outside the world."))?;
            let block = call.state.blocks.info(call.source, state)?;
            let solid = block.traits.legacy_solid;
            values.push(Material {
                solid,
                air: block.traits.air,
                harmful: solid
                    || matches!(
                        split_state(&block.name).0,
                        "minecraft:lava" | "minecraft:fire" | "minecraft:soul_fire"
                    ),
            });
        }
        Ok(Self { min_y, values })
    }

    fn at(&self, y: i32) -> Material {
        self.values
            .get(y.wrapping_sub(self.min_y) as usize)
            .copied()
            .unwrap_or(AIR)
    }

    fn can_stand(&self, y: i32) -> bool {
        self.at(y - 1).solid && !self.at(y).harmful && !self.at(y + 1).harmful
    }

    fn try_level(
        &self,
        heights: impl Iterator<Item = i32>,
        mut teleport: impl FnMut(i32) -> Result<bool>,
    ) -> Result<Option<i32>> {
        for y in heights {
            if self.can_stand(y) && teleport(y)? {
                return Ok(Some(y));
            }
        }
        Ok(None)
    }
}

fn teleport(call: &mut Call, point: Point, y: i32) -> Result<bool> {
    Ok(call.source.teleport_player(
        f64::from(point.x) + 0.5,
        f64::from(y),
        f64::from(point.z) + 0.5,
    )?)
}

/// Used after generation as well as by /unstuck and the navigation tool.
pub(super) fn find_free_position(call: &mut Call, start: Point) -> Result<()> {
    free_position(call, start)?.apply(call)
}

/// WorldEdit buffers generated blocks until command completion. Capture its
/// original column now, then teleport only if generation returned successfully.
pub(super) struct FreePosition {
    start: Point,
    levels: Vec<i32>,
}

pub(super) fn free_position(call: &mut Call, start: Point) -> Result<FreePosition> {
    if !call.is_player {
        return Ok(FreePosition {
            start,
            levels: Vec::new(),
        });
    }
    let config = crate::settings::load(call.source)?;
    let begin = start.y.max(call.pos.min_y);
    let end = headroom(begin, call.pos.max_y, config.vertical_height);
    let column = Column::read(call, start, begin, end)?;
    Ok(FreePosition {
        start,
        levels: column.free_levels(begin, end),
    })
}

impl Column {
    /// Match findFreePosition: if the starting pair is clear, stay put.
    /// On a failed teleport the next candidate must follow a solid block.
    fn free_levels(&self, begin: i32, end: i32) -> Vec<i32> {
        let mut levels = Vec::new();
        let mut free = 0;
        for y in begin..=end {
            if self.at(y).solid {
                free = 0;
            } else {
                free += 1;
            }
            if free == 2 {
                if y - 1 == begin {
                    break;
                }
                levels.push(y - 1);
            }
        }
        levels
    }
}

impl FreePosition {
    pub(super) fn apply(self, call: &mut Call) -> Result<()> {
        for y in self.levels {
            if teleport(call, self.start, y)? {
                break;
            }
        }
        Ok(())
    }
}

pub(super) fn unstuck(call: &mut Call, args: &mut Arguments) -> Result<()> {
    args.finish()?;
    player(call)?;
    let start = Point::floor(call.pos);
    find_free_position(call, start)?;
    call.info("There you go!")
}

pub(super) fn levels(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let levels = args.integer("[levels]", 1)?;
    args.finish()?;
    player(call)?;
    let config = crate::settings::load(call.source)?;
    let up = call.literal == "ascend";
    let point = Point::floor(call.pos);
    let column = Column::read(call, point, call.pos.min_y, call.pos.max_y)?;
    let mut count = 0;
    let mut feet = point.y;
    loop {
        let destination = if up {
            let min = call.pos.min_y.max(feet.saturating_add(1));
            let max = headroom(min, call.pos.max_y, config.vertical_height);
            column.try_level(min..=max, |y| teleport(call, point, y))?
        } else {
            let top = feet.saturating_sub(1).min(call.pos.max_y + 1);
            column.try_level((call.pos.min_y + 1..=top).rev(), |y| {
                teleport(call, point, y)
            })?
        };
        let Some(next) = destination else { break };
        feet = next;
        count += 1;
        if count == levels {
            break;
        }
    }
    if count == 0 {
        return Err(Error::message(if up { NO_UP } else { NO_DOWN }));
    }
    let verb = if up { "Ascended" } else { "Descended" };
    call.info(format!("{verb} {count} levels."))
}

pub(super) fn jump(call: &mut Call, range: u32) -> Result<()> {
    let point = trace(call, Target::Solid, range)?.ok_or_else(|| Error::message(NO_JUMP))?;
    find_free_position(call, point)
}

// AbstractPlayerActor.setOnGround includes a two-block offset after
// choosing the lesser of the world floor and the search limit. Outside
// build height the world reads as air, so only query the intersection.
fn ground_range(y: i32, min: i32, max: i32, height: i32) -> std::ops::RangeInclusive<i32> {
    let start = y.max(min);
    let bottom = ground_floor(start, min, height).max(min);
    bottom..=start.min(max)
}

pub(super) fn thru(call: &mut Call, range: u32) -> Result<()> {
    let point = trace(call, Target::BeyondWall, range)?.ok_or_else(|| Error::message(NO_THRU))?;
    let config = crate::settings::load(call.source)?;
    let heights = ground_range(
        point.y,
        call.pos.min_y,
        call.pos.max_y,
        config.vertical_height,
    );
    let column = Column::read(call, point, *heights.start(), *heights.end())?;
    for y in heights.rev() {
        if column.at(y).solid && teleport(call, point, y + 1)? {
            break;
        }
    }
    Ok(())
}

pub(super) fn travel(call: &mut Call, args: &mut Arguments) -> Result<()> {
    args.finish()?;
    player(call)?;
    if call.literal == "jumpto" {
        jump(call, 300)?;
        call.info("Poof!")
    } else {
        thru(call, 6)?;
        call.info("Woosh!")
    }
}

pub(super) fn hpos(call: &mut Call, args: &mut Arguments) -> Result<()> {
    args.finish()?;
    player(call)?;
    let target =
        trace(call, Target::Existing, 300)?.ok_or_else(|| Error::message("No block in sight!"))?;
    let message = call.state.selector.set(call.literal == "/hpos2", target)?;
    call.info(message)
}

pub(super) fn elevate(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let ceiling = call.literal == "ceil";
    let amount = if ceiling {
        args.integer("[clearance]", 0)?.max(0)
    } else {
        super::arguments::integer(args.required("<distance>")?, "<distance>")?
    };
    args.finish()?;
    player(call)?;
    let point = Point::floor(call.pos);
    let config = crate::settings::load(call.source)?;
    let start = point.y.max(call.pos.min_y);
    let column = Column::read(call, point, start.saturating_sub(1), call.pos.max_y)?;
    let feet = if ceiling {
        let y = start.saturating_add(2);
        let max = call.pos.max_y.min(y.wrapping_add(config.vertical_height));
        let top = (y..=max).find(|&height| column.at(height).solid);
        top.filter(|_| column.at(y).air)
            .and_then(|top| ceiling_feet(top, start, amount))
            .ok_or_else(|| Error::message(NO_UP))?
    } else {
        let max = (call.pos.max_y + 1).min(start.wrapping_add(amount));
        if max < start || (start + 1..=max + 1).any(|y| column.at(y).solid) {
            return Err(Error::message("You would hit something above you."));
        }
        max
    };
    let always_glass = args.flag('g') || config.navigation_glass && !args.flag('f');
    let fly = !always_glass && call.source.set_flying(true)?;
    if !fly && !column.at(feet.wrapping_sub(1)).solid {
        let mut edits = Edits::default();
        edits.push(
            Point::new(point.x, feet.wrapping_sub(1), point.z).into(),
            call.block("glass")?,
        );
        // The temporary glass support has an independent edit session and is
        // not recorded in the actor's edit history.
        call.source.apply_into(&edits, &mut [-1])?;
    }
    teleport(call, point, feet)?;
    call.info("Woosh!")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refused_teleport_continues_in_the_original_search_direction() {
        let floor = Material {
            solid: true,
            air: false,
            harmful: true,
        };
        let levels = Column {
            min_y: 0,
            values: vec![floor, AIR, AIR, floor, AIR, AIR],
        };
        let mut attempts = Vec::new();
        let up = levels
            .try_level(0..=6, |y| {
                attempts.push(y);
                Ok(y == 4)
            })
            .unwrap();
        assert_eq!(attempts, [1, 4]);
        assert_eq!(up, Some(4));
        attempts.clear();
        let down = levels
            .try_level((0..=6).rev(), |y| {
                attempts.push(y);
                Ok(false)
            })
            .unwrap();
        assert_eq!(attempts, [4, 1]);
        assert_eq!(down, None);
    }

    #[test]
    fn ground_search_preserves_the_stock_two_level_floor_offset() {
        assert_eq!(ground_range(320, -64, 319, 256), -62..=319);
        assert_eq!(ground_range(192, -64, 319, 256), -62..=192);
        assert_eq!(ground_range(191, -64, 319, 256), -63..=191);
        assert_eq!(ground_range(190, -64, 319, 256), -64..=190);
        assert_eq!(ground_range(-65, -64, 319, 256), -64..=-64);
    }

    #[test]
    fn standing_needs_floor_headroom_and_safe_materials() {
        let solid = Material {
            solid: true,
            air: false,
            harmful: true,
        };
        let fire = Material {
            solid: false,
            air: false,
            harmful: true,
        };
        let column = Column {
            min_y: -3,
            values: vec![solid, AIR, AIR, solid, fire, AIR, solid],
        };
        assert!(column.can_stand(-2));
        assert!(!column.can_stand(-1));
        assert!(!column.can_stand(1));
        assert!(column.can_stand(4));
        assert!(!column.can_stand(-4));
    }
}

#[cfg(test)]
mod buffered_generation {
    use super::*;

    #[test]
    fn navigation_uses_original_headroom_and_retries_above_obstructions() {
        let occupied = Material {
            solid: true,
            air: false,
            harmful: true,
        };
        let levels = |feet| {
            Column {
                min_y: 160,
                values: vec![feet, AIR, AIR, AIR, occupied, AIR, AIR],
            }
            .free_levels(160, 166)
        };
        assert!(levels(AIR).is_empty());
        assert_eq!(levels(occupied), [161, 165]);
    }
}
