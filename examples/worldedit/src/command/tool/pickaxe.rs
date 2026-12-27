// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! SuperPickaxeCommands. Left clicks on the six items recognized by
//! AbstractPlayerActor take priority over an item's ordinary tool binding.
use super::{Arguments, Call, Error, Point, Result, flood, player};
use crate::{
    command::{
        arguments::{double, integer},
        performance,
    },
    edit_session::{self, mining::Mining},
    function::split_state,
    regions::CuboidRegion,
};

#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Pickaxe {
    enabled: bool,
    mode: Mode,
    revision: u32,
}

#[derive(Debug, Default, Clone, Copy)]
pub(super) enum Mode {
    #[default]
    Single,
    Area(i32),
    Recursive(f64),
}

pub(in crate::command) fn toggle(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let requested = args
        .next()
        .map(|word| performance::boolean(word, "[superPickaxe]"))
        .transpose()?;
    args.finish()?;
    player(call)?;
    let pick = call.wands.pickaxe;
    if requested == Some(pick.enabled) {
        return Err(Error::message(if pick.enabled {
            "Super pickaxe already enabled."
        } else {
            "Super pickaxe already disabled."
        }));
    }
    let enabled = !pick.enabled;
    call.wands
        .update(call.source, |wands| wands.pickaxe.enabled = enabled)?;
    call.info(if enabled {
        "Super pickaxe enabled."
    } else {
        "Super pickaxe disabled."
    })
}

pub(in crate::command) fn select(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let mode = match call.literal {
        "area" => Mode::Area(integer(args.required("<range>")?, "<range>")?),
        "recursive" => Mode::Recursive(double(args.required("<range>")?, "<range>", "any double")?),
        _ => Mode::Single,
    };
    args.finish()?;
    player(call)?;
    if !matches!(mode, Mode::Single) && !super::check_range(call, mode.range())? {
        return Ok(());
    }
    call.wands.update(call.source, |wands| {
        wands.external_pick = None;
        wands.pickaxe.select(mode);
        wands.pickaxe.enable(true);
    })?;
    call.info(format!(
        "Mode is now {}. Left click with a pickaxe. // to disable.",
        call.literal
    ))
}

impl Pickaxe {
    pub(super) fn select(&mut self, mode: Mode) {
        self.mode = mode;
        self.revision = self.revision.wrapping_add(1);
    }

    pub(super) fn enable(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    // The public object survives a toggle but an explicit selection,
    // even with identical arguments, creates a new tool.
    pub(super) fn projection(self, radius: &mut f64) -> i64 {
        *radius = self.mode.range();
        let code = match self.mode {
            Mode::Single => 1,
            Mode::Area(_) => 2,
            Mode::Recursive(_) => 3,
        };
        (i64::from(self.revision) << 8) | code
    }

    pub(super) fn items(self) -> &'static [&'static str] {
        if !self.enabled {
            return &[];
        }
        &[
            "minecraft:wooden_pickaxe",
            "minecraft:golden_pickaxe",
            "minecraft:stone_pickaxe",
            "minecraft:iron_pickaxe",
            "minecraft:diamond_pickaxe",
            "minecraft:netherite_pickaxe",
        ]
    }

    pub(super) fn held(self, item: &str) -> Option<Mode> {
        self.items().contains(&item).then_some(self.mode)
    }
}

impl Mode {
    pub(super) fn permission(self) -> &'static str {
        match self {
            Self::Single => "worldedit:superpickaxe",
            Self::Area(_) => "worldedit:superpickaxe.area",
            Self::Recursive(_) => "worldedit:superpickaxe.recursive",
        }
    }
    fn range(self) -> f64 {
        match self {
            Self::Single => 0.,
            Self::Area(r) => r.into(),
            Self::Recursive(r) => r,
        }
    }

    fn visit(
        self,
        origin: Point,
        bounds: CuboidRegion,
        mut mine: impl FnMut(Point, usize) -> Result<bool>,
    ) -> Result<()> {
        match self {
            Self::Recursive(r) => flood::visit(origin, r, bounds, mine),
            Self::Area(r) if r < 0 => Ok(()),
            Self::Single | Self::Area(_) => {
                // The area tool iterates XYZ, independently of the XZY storage layout.
                let lo = bounds.min();
                let hi = bounds.max();
                for x in lo.x..=hi.x {
                    for y in lo.y..=hi.y {
                        for z in lo.z..=hi.z {
                            let p = Point::new(x, y, z);
                            mine(p, bounds.index(p).expect("inside pickaxe bounds"))?;
                        }
                    }
                }
                Ok(())
            }
        }
    }

    pub(super) fn act(self, call: &mut Call, origin: Point) -> Result<bool> {
        // RecursivePickaxe compares distance squared to range squared,
        // including negative fractions. AreaPickaxe instead uses signed loops.
        let radius = match self {
            Self::Area(r) => r.max(0),
            _ => self.range().abs().floor() as i32,
        };
        let delta = Point::new(radius, radius, radius);
        let bounds = CuboidRegion::new(origin - delta, origin + delta).bounded(call.pos);
        bounds.checked_len()?;
        let Some(center) = bounds.index(origin) else {
            return Ok(false);
        };
        let cells = edit_session::read(call.source, bounds)?;
        let initial = call.state.blocks.info(call.source, cells[center])?;
        let single = matches!(self, Self::Single);
        if !single && initial.traits.air {
            return Ok(false);
        }
        let id = split_state(&initial.name).0.to_owned();
        if id == "minecraft:bedrock" && !call.source.has_permission("worldedit:override.bedrock")? {
            return Ok(false);
        }
        let config = call.wands.config();
        let drops = if single {
            config.pickaxe_drop
        } else {
            config.pickaxe_many_drop
        };
        let mut miner = Mining::new(call.block("air")?, drops, !single);
        let result = call.edit(|edit| {
            let visit = self.visit(origin, bounds, |at, index| {
                let state = cells[index];
                if state != cells[center] {
                    let (source, blocks) = edit.registry();
                    if split_state(&blocks.info(source, state)?.name).0 != id {
                        return Ok(false);
                    }
                }
                miner.push(edit, at, state)?;
                Ok(true)
            });
            // A block limit can fall inside the final pending batch.
            miner.finish(edit)?;
            visit
        });
        match result {
            Ok(_) => Ok(true),
            Err(Error::ChangeLimit(_)) => Err(Error::message("Max blocks change limit reached.")),
            Err(error) => Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recursive_range_is_squared_but_area_range_is_signed() {
        let p = Point::new(32, -8, 35);
        let delta = Point::new(2, 2, 2);
        let bounds = CuboidRegion::new(p - delta, p + delta);
        for (mode, n) in [
            (Mode::Recursive(-1.), 7),
            (Mode::Recursive(1.5), 19),
            (Mode::Area(-1), 0),
            (Mode::Area(2), 125),
        ] {
            let mut points = Vec::new();
            mode.visit(p, bounds, |at, _| {
                points.push(at);
                Ok(true)
            })
            .unwrap();
            assert_eq!(points.len(), n);
            if n == 125 {
                assert_eq!(points[1], p - delta + Point::SOUTH);
            }
        }
    }
    #[test]
    fn mode_survives_toggle_and_only_applies_to_the_stock_item_set() {
        let mut pick = Pickaxe {
            mode: Mode::Area(2),
            revision: 0,
            enabled: false,
        };
        assert!(pick.held("minecraft:stone_pickaxe").is_none());
        pick.enabled = true;
        assert!(matches!(
            pick.held("minecraft:stone_pickaxe"),
            Some(Mode::Area(2))
        ));
        assert!(pick.held("minecraft:copper_pickaxe").is_none());
        assert!(pick.held("custom:stone_pickaxe").is_none());
        let mut wands = super::super::Wands {
            pickaxe: pick,
            ..Default::default()
        };
        assert_eq!(wands.items().count(), 6);
        assert!(wands.items().all(|key| pick.held(key).is_some()));
        wands.pickaxe.enabled = false;
        assert!(wands.items().next().is_none());
    }
}
