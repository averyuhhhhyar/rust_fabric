// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! CreatureButcher, EntityRemover and the command permission checks.
use super::{
    Arguments, Call, Error, Point, Result,
    arguments::integer,
    feedback::{PURPLE, span},
};
use fabric::{
    java::{JObject, Java},
    server::commands::Context,
};

const ACCEPTED: &str =
    "projectiles, items, paintings, itemframes, boats, minecarts, tnt, xp, or all";
pub(super) const TYPES: &[&str] = &[
    "projectiles",
    "items",
    "paintings",
    "itemframes",
    "boats",
    "minecarts",
    "tnt",
    "xp",
    "all",
];

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Target {
    Mobs,
    Projectiles,
    Items,
    FallingBlocks,
    Paintings,
    Frames,
    Boats,
    Carts,
    Tnt,
    Experience,
    All,
}

impl Target {
    fn parse(raw: &str) -> Result<Self> {
        Ok(match raw {
            "projectile" | "projectiles" | "arrow" | "arrows" => Self::Projectiles,
            "item" | "items" | "drop" | "drops" => Self::Items,
            "fallingblock" | "fallingblocks" | "fallingsand" | "fallinggravel" => {
                Self::FallingBlocks
            }
            "painting" | "paintings" | "art" => Self::Paintings,
            "itemframe" | "itemframes" => Self::Frames,
            "boat" | "boats" => Self::Boats,
            "cart" | "carts" | "minecart" | "minecarts" => Self::Carts,
            "tnt" => Self::Tnt,
            "xp" => Self::Experience,
            "all" => Self::All,
            _ => {
                return Err(Error::bad_value(
                    "<remover>",
                    format!("Acceptable types: {ACCEPTED}"),
                    ACCEPTED,
                ));
            }
        })
    }

    fn name(self) -> &'static str {
        match self {
            Self::Mobs => "mobs",
            Self::Projectiles => "projectiles",
            Self::Items => "items",
            Self::FallingBlocks => "fallingblocks",
            Self::Paintings => "paintings",
            Self::Frames => "itemframes",
            Self::Boats => "boats",
            Self::Carts => "minecarts",
            Self::Tnt => "tnt",
            Self::Experience => "xp",
            Self::All => "all",
        }
    }
}

// Bit positions follow CreatureButcher.Flags. Friendly is a shorthand for
// every category except armor stands. Each category still needs permission.
const CATEGORIES: [(char, &str); 8] = [
    ('p', "worldedit:butcher.pets"),
    ('n', "worldedit:butcher.npcs"),
    ('a', "worldedit:butcher.animals"),
    ('g', "worldedit:butcher.golems"),
    ('b', "worldedit:butcher.ambient"),
    ('t', "worldedit:butcher.tagged"),
    ('r', "worldedit:butcher.armorstands"),
    ('w', "worldedit:butcher.water"),
];

#[derive(Debug, Clone, Copy, Default)]
pub(in crate::command) struct Categories(u8);
impl Categories {
    pub(in crate::command) fn requested(args: &Arguments) -> Self {
        let mut flags = 0;
        for (bit, (letter, _)) in CATEGORIES.iter().copied().enumerate() {
            if args.flag(letter) || (args.flag('f') && letter != 'r') {
                flags |= 1 << bit;
            }
        }
        Self(flags)
    }
    pub(in crate::command) fn permitted(mut self, source: &mut Context) -> fabric::Result<Self> {
        for (bit, (_, permission)) in CATEGORIES.iter().copied().enumerate() {
            let mask = 1 << bit;
            if self.0 & mask != 0 && !source.has_permission(permission)? {
                self.0 &= !mask;
            }
        }
        Ok(self)
    }
}

#[allow(clippy::too_many_arguments)]
#[fabric::java_method(
    class = "dev.rustfabric.worldedit.EntityRemovals",
    name = "remove",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;IIDZLjava/lang/String;I)I"
)]
fn remove(
    java: &mut Java,
    level: &JObject<'_>,
    x: i32,
    z: i32,
    radius: f64,
    everywhere: bool,
    target: &str,
    flags: i32,
) -> fabric::Result<i32> {
}

fn apply(
    call: &mut Call,
    origin: Point,
    radius: f64,
    everywhere: bool,
    target: Target,
    flags: Categories,
) -> Result<i32> {
    let flags = flags.permitted(call.source)?;
    Ok(call.source.with_level_java(|java, level| {
        remove(
            java,
            level,
            origin.x,
            origin.z,
            radius,
            everywhere,
            target.name(),
            i32::from(flags.0),
        )
    })?)
}

pub(in crate::command) fn brush(
    call: &mut Call,
    origin: Point,
    radius: f64,
    flags: Categories,
) -> Result<()> {
    // A negative brush radius still creates a cylinder. Only the explicit
    // command form interprets -1 as all loaded entities.
    apply(call, origin, radius, false, Target::Mobs, flags)?;
    Ok(())
}

pub(super) fn run(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let (target, radius, flags) = if call.literal == "butcher" {
        let config = crate::settings::load(call.source)?;
        let raw = args.next().map(|s| integer(s, "[radius]")).transpose()?;
        args.finish()?;
        if raw.unwrap_or(config.butcher_default_radius) < -1 || config.butcher_max_radius < -1 {
            return Err(Error::message("Use -1 to remove all mobs in loaded chunks"));
        }
        let mut radius = raw.unwrap_or(config.butcher_default_radius);
        if config.butcher_max_radius != -1 {
            if raw == Some(-1) {
                radius = config.butcher_max_radius;
            }
            radius = radius.min(config.butcher_max_radius);
        }
        (Target::Mobs, radius, Categories::requested(args))
    } else {
        let target = Target::parse(args.required("<remover>")?)?;
        let radius = integer(args.required("<radius>")?, "<radius>")?;
        args.finish()?;
        if radius < -1 {
            return Err(Error::message(
                "Use -1 to remove all entities in loaded chunks",
            ));
        }
        (target, radius, Categories::default())
    };
    let origin = call.origin()?;
    call.require_world()?;
    let removed = apply(call, origin, f64::from(radius), radius < 0, target, flags)?.to_string();
    if target == Target::Mobs {
        call.source.reply_styled(&[
            span(&removed, PURPLE),
            span(" mobs have been killed in a radius of ", PURPLE),
            span(&radius.to_string(), PURPLE),
            span(".", PURPLE),
        ])?;
    } else {
        call.source.reply_styled(&[
            span(&removed, PURPLE),
            span(" entities have been marked for removal.", PURPLE),
        ])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::arguments::FlagRules;
    #[test]
    fn friendly_excludes_stands() {
        let parse = |s| {
            Categories::requested(
                &Arguments::parse([s], FlagRules::from_usage("[-pngabtfrw] [radius]")).unwrap(),
            )
            .0
        };
        assert_eq!(parse("-f"), 0xbf);
        assert_eq!(parse("-fr"), 0xff);
        assert_eq!(parse("-pag"), 13);
    }
    #[test]
    fn exact_lowercase_aliases_include_unlisted_falling_blocks() {
        for &name in TYPES {
            assert_eq!(Target::parse(name).unwrap().name(), name);
        }
        for name in [
            "fallingblock",
            "fallingblocks",
            "fallingsand",
            "fallinggravel",
        ] {
            assert_eq!(Target::parse(name).unwrap(), Target::FallingBlocks);
        }
        for name in [
            "Items",
            "mob",
            "item_frame",
            "frames",
            "falling",
            "fallingwater",
        ] {
            assert!(Target::parse(name).is_err());
        }
    }
}
