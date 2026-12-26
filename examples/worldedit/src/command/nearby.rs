// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! UtilityCommands uses an apothem for removal and an inclusive radius
//! for replacement. Both include the actor's placement position.

use super::{
    Arguments, Call,
    arguments::{integer, number_error},
    region::replacement,
};
use crate::{
    Error, Result, function::Pattern, math::BlockVector3 as Point, regions::CuboidRegion, settings,
};

pub(super) fn height(input: Option<&str>, default: i32) -> Result<i32> {
    match input {
        None | Some("default-vertical-height") => Ok(default),
        Some(value) => crate::util::numbers::integer(value)
            .ok_or_else(|| Error::bad_value("[height]", number_error(value), "Any integer")),
    }
}

fn column(origin: Point, size: i32, height: i32, above: bool) -> Option<CuboidRegion> {
    if height < 1 {
        return None;
    }
    let outward = size - 1;
    let dy = if above { height - 1 } else { 1 - height };
    Some(CuboidRegion::new(
        origin - Point::new(outward, 0, outward),
        origin + Point::new(outward, dy, outward),
    ))
}

fn centered(origin: Point, radius: i32) -> CuboidRegion {
    let diff = Point::new(radius, radius, radius);
    CuboidRegion::new(origin - diff, origin + diff)
}

pub(super) fn remove_vertical(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let size = args.integer("[size]", 1)?.max(1);
    let config = settings::load(call.source)?;
    let height = height(args.next(), config.vertical_height)?;
    args.finish()?;
    config.check_radius(f64::from(size))?;
    let origin = call.origin()?;
    let Some(region) = column(origin, size, height, call.literal == "removeabove") else {
        // Preserve the stock two-line error without fabricating a Java trace.
        const DIAGNOSTIC: &str = "java.lang.IllegalArgumentException: height >= 1";
        eprintln!("WorldEdit /{}: {DIAGNOSTIC} (given {height})", call.literal);
        call.source.reply(
            "Please report this error: [See console]",
            super::feedback::RED,
        )?;
        call.source.reply_rich(&[
            fabric::server::chat::RichSpan::new(DIAGNOSTIC).hover(DIAGNOSTIC, None)
        ])?;
        return Ok(());
    };
    let region = region.bounded(call.pos);
    let mut air = Pattern::Block(call.block("minecraft:air")?);
    let count = call.edit(|edit| edit.set_blocks(region, &mut air, None))?;
    call.info(format!("{count} blocks have been removed."))
}

pub(super) fn remove(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let extinguish = call.literal == "extinguish";
    // Extinguish only removes minecraft:fire, not soul fire.
    let input = if extinguish {
        "minecraft:fire"
    } else {
        args.required("<mask>")?
    };
    let mut mask = call.mask(input, "<mask>")?;
    let config = settings::load(call.source)?;
    let size = match args.next() {
        Some(value) => integer(value, "[radius]")?.max(1),
        None if extinguish => config.extinguish_radius(),
        None => 50,
    };
    args.finish()?;
    config.check_radius(f64::from(size))?;
    if size < 1 {
        return Err(Error::message("apothem >= 1"));
    }
    let region = centered(call.origin()?, size - 1).bounded(call.pos);
    let mut air = Pattern::Block(call.block("minecraft:air")?);
    let count = call.edit(|edit| edit.set_blocks(region, &mut air, Some(&mut mask)))?;
    if extinguish {
        call.info(format!("{count} fires have been extinguished."))
    } else {
        call.info(format!("{count} blocks have been removed."))
    }
}

pub(super) fn replace(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let radius = integer(args.required("<radius>")?, "<radius>")?.max(1);
    let (mut mask, mut pattern) = replacement(call, args)?;
    call.check_radius(radius)?;
    let region = centered(call.origin()?, radius).bounded(call.pos);
    let count = call.edit(|edit| edit.set_blocks(region, &mut pattern, Some(&mut mask)))?;
    call.info(format!("{count} blocks have been replaced."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn column_apothem_and_height_include_the_placement_position() {
        let p = Point::new(-1, 49, 7);
        for above in [false, true] {
            let one = column(p, 1, 1, above).unwrap();
            assert_eq!(one.min(), p);
            assert_eq!(one.max(), p);
            let region = column(p, 2, 4, above).unwrap();
            assert_eq!(region.size(), Point::new(3, 4, 3));
            assert_eq!(region.min().y, if above { 49 } else { 46 });
            assert_eq!(region.max().y, if above { 52 } else { 49 });
            assert!(column(p, 2, 0, above).is_none());
        }
        assert_eq!(centered(p, 0).volume(), 1);
        assert_eq!(centered(p, 1).volume(), 27);
    }

    #[test]
    fn height_converter_accepts_the_literal_used_by_piston() {
        assert_eq!(height(None, 1024).unwrap(), 1024);
        assert_eq!(height(Some("default-vertical-height"), 1024).unwrap(), 1024);
        assert_eq!(height(Some("+２"), 17).unwrap(), 2);
        assert!(height(Some("9.0"), 20).is_err());
    }
}
