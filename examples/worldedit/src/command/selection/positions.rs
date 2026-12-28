// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! SelectionCommands.pos accepts one optional primary and a variable tail.
//! Convert the entire input before changing the actor's selector. Piston
//! retries an invalid optional first argument as the variable second one.
use super::{Arguments, Call, coordinates, describe_position};
use crate::{Error, Expected, Result, math::BlockVector3 as Point, regions::SelectionMode};

pub(in crate::command) const CHOICES: &[&str] = &[
    "cuboid",
    "extend",
    "poly",
    "polyextend",
    "ellipsoid",
    "sphere",
    "cyl",
    "convex",
];
const ARG: &str = "[pos2...]";

struct Positions {
    primary: Point,
    secondary: Vec<Point>,
    switch: Option<SelectionMode>,
}

impl Positions {
    fn parse(args: &mut Arguments, default: Option<Point>) -> Result<Self> {
        let switch = args
            .option('s')
            .map(|raw| {
                SelectionMode::parse(raw).ok_or_else(|| {
                    Error::invalid(
                        "[-s <selectorChoice>]",
                        format!("Not a valid argument: {raw}"),
                        Expected::Choices(CHOICES),
                    )
                })
            })
            .transpose()?;
        let primary = args.next().map(|raw| coordinates(raw, ARG)).transpose()?;
        let mut secondary = Vec::new();
        while let Some(raw) = args.next() {
            match coordinates(raw, ARG) {
                Ok(point) => secondary.push(point),
                Err(error) if secondary.is_empty() => return Err(error),
                Err(_) => return Err(Error::usage("Too many arguments.")),
            }
        }
        let missing = || Error::message("You must provide coordinates as console.");
        let primary = primary.or(default).ok_or_else(missing)?;
        if secondary.is_empty() {
            secondary.push(default.ok_or_else(missing)?);
        }
        Ok(Self {
            primary,
            secondary,
            switch,
        })
    }
}

pub(in crate::command) fn run(call: &mut Call, args: &mut Arguments) -> Result<()> {
    call.require_world()?;
    let positions = Positions::parse(args, call.is_player.then(|| Point::floor(call.pos)))?;
    if let Some(mode) = positions.switch {
        call.state.selector.clear();
        call.state.selector.convert(mode, call.pos)?;
        call.info(mode.message())?;
    }
    let selector = &mut call.state.selector;
    selector.update(false, positions.primary);
    for point in positions.secondary {
        selector.update(true, point);
    }
    let selection = selector.selection()?;
    describe_position(call, &selection)?;
    call.info("Positions updated.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::arguments::FlagRules;
    use crate::regions::Selector;
    const RULES: FlagRules = FlagRules::from_usage("[pos1] [pos2...] [-s <selectorChoice>]");

    fn select(words: &str, player: Option<Point>) -> Result<Positions> {
        let mut args = Arguments::parse(words.split_whitespace(), RULES)?;
        Positions::parse(&mut args, player)
    }

    #[test]
    fn convex_aliases_and_case_variants_accept_the_same_coordinates() {
        for choice in ["convex", "hull", "HULL", "polyhedron", "PolyHedron"] {
            let raw = format!("-s {choice} 31,160,31 33,160,31 31,161,31 31,160,33");
            let positions = select(&raw, None).unwrap();
            assert_eq!(positions.switch, Some(SelectionMode::Convex));
            assert_eq!(positions.secondary.len(), 3);
        }
        assert_eq!(
            SelectionMode::parse("ſphere"),
            SelectionMode::parse("sphere")
        );
        assert_eq!(SelectionMode::parse("CUBOİD"), Some(SelectionMode::Cuboid));
        assert!(SelectionMode::parse("polyh").is_none());
    }

    #[test]
    fn player_and_console_defaults_are_independent() {
        let p = Point::new(7, 64, 9);
        let both = select("", Some(p)).unwrap();
        assert_eq!(both.primary, p);
        assert_eq!(both.secondary, [p]);
        assert!(select("", None).is_err());
        assert!(select("3,4,5", None).is_err());
        let one = select("-2,3,4", Some(p)).unwrap();
        assert_eq!(one.primary, Point::new(-2, 3, 4));
        assert_eq!(one.secondary, [p]);
    }

    #[test]
    fn grouped_positions_preserve_order_and_switch_modes() {
        let mut selector = Selector::default();
        for (choice, a, b) in [
            ("cuboid", Point::new(9, 3, 7), Point::new(3, 6, 2)),
            ("ExTeNd", Point::new(2, 3, 2), Point::new(9, 6, 12)),
        ] {
            let args = select(&format!("9,3,7 -s {choice} 2,4,12 3,6,2"), None).unwrap();
            selector.switch(args.switch.unwrap());
            selector.update(false, args.primary);
            for p in args.secondary {
                selector.update(true, p);
            }
            let region = selector.region().unwrap();
            assert_eq!((region.pos1, region.pos2), (a, b));
        }
        assert!(selector.set(true, Point::new(4, 4, 4)).is_err());
        assert_eq!(
            selector.set(false, Point::ZERO).unwrap(),
            "Started selection at (0, 0, 0) (1)."
        );
    }

    #[test]
    fn coordinates_parse_before_component_count_and_extra_tail_diagnostics() {
        for (raw, want) in [
            ("me", "For input string: \"me\""),
            ("0 1", "Must have exactly 3 vector components"),
            ("1,2,three", "For input string: \"three\""),
        ] {
            assert!(
                matches!(select(raw,None),Err(Error::Invalid{arg,reason,..}) if arg==ARG && reason==want)
            );
        }
        assert!(
            matches!(select("1,2,3 4,5,6 7,x,9",None),Err(Error::Usage(reason)) if reason=="Too many arguments.")
        );
        assert!(
            matches!(select("-s missing",None),Err(Error::Invalid{arg,..}) if arg=="[-s <selectorChoice>]")
        );
    }
}
