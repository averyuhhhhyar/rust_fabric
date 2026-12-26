// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! SelectionCommands, ExpandCommands and the actor's placement settings.
pub(super) mod positions;
use super::{
    Arguments, Call,
    arguments::{coordinates, direction, integer},
    feedback::{GOLD, GRAY, PURPLE, YELLOW, rich},
};
use crate::local_session::{Placement, PlacementType};
use crate::{
    Error, Result, edit_session, function::split_state, math::BlockVector3 as Point,
    regions::CuboidRegion,
};
use fabric::server::chat::{Click, RichSpan};
use std::collections::BTreeMap;

pub(super) fn position(call: &mut Call, args: &mut Arguments) -> Result<()> {
    call.require_world()?;
    let point = match args.next() {
        Some(raw) => coordinates(raw, "[coordinates]")?,
        None if call.is_player => Point::floor(call.pos),
        None => return Err(Error::message("You must provide coordinates as console.")),
    };
    args.finish()?;
    let message = call.state.selector.set(call.literal == "/pos2", point)?;
    call.info(message)
}

pub(super) fn select(call: &mut Call, args: &mut Arguments) -> Result<()> {
    call.require_world()?;
    let mode = args.next();
    if mode == Some("") {
        return Err(Error::usage("Not enough arguments."));
    }
    args.finish()?;
    match mode {
        None => {
            call.state.selector.clear();
            call.info("Selection cleared.")
        }
        Some(choice) => {
            let Some(mode) = crate::regions::SelectionMode::parse(choice) else {
                return modes(call);
            };
            call.state.selector.switch(mode);
            call.info(mode.message())?;
            if args.flag('d') {
                let code = match mode {
                    crate::regions::SelectionMode::Cuboid => "CUBOID",
                    crate::regions::SelectionMode::Extend => "EXTENDING_CUBOID",
                };
                call.info(format!("Default selector set to {code}."))?;
            }
            Ok(())
        }
    }
}

fn modes(call: &mut Call) -> Result<()> {
    const MODES: [(&str, &str); 8] = [
        ("cuboid", "Select two corners of a cuboid"),
        ("extend", "Extending cuboid selection mode"),
        ("poly", "Select a 2D polygon with height"),
        ("polyextend", "Extending 2D polygonal selection mode"),
        ("ellipsoid", "Select an ellipsoid"),
        ("sphere", "Select a sphere"),
        ("cyl", "Select a cylinder"),
        ("convex", "Select a convex polyhedral"),
    ];
    let links = MODES.map(|(name, _)| format!("//sel {name}"));
    let rule = rich("---------------", YELLOW).strikethrough();
    let mut parts = vec![
        rule,
        RichSpan::new(" "),
        RichSpan::new("Selection modes"),
        RichSpan::new(" "),
        rule,
        RichSpan::new("\n"),
        rich("Select one of the modes below:", GRAY),
    ];
    for ((name, desc), link) in MODES.into_iter().zip(&links) {
        parts.extend([
            RichSpan::new("\n"),
            rich(name, GOLD)
                .hover("Click to select", None)
                .click(Click::Suggest(link)),
            RichSpan::new(": "),
            RichSpan::new(desc),
        ]);
    }
    call.source.reply_rich(&parts)?;
    Ok(())
}

fn describe_position(call: &mut Call, label: &str, point: Point) -> Result<()> {
    let copied = format!("{},{},{}", point.x, point.y, point.z);
    call.source.reply_rich(&[
        rich(label, PURPLE),
        rich(&point.to_string(), PURPLE)
            .hover("Click to copy", None)
            .click(Click::Copy(&copied)),
    ])?;
    Ok(())
}

pub(super) fn size(call: &mut Call, args: &mut Arguments) -> Result<()> {
    args.finish()?;
    let r = if args.flag('c') {
        let clip = super::clipboard::holder(call)?;
        call.info(format!("Offset: {}", clip.data.origin))?;
        clip.data.region
    } else {
        let region = call.region()?;
        call.info("Type: cuboid")?;
        describe_position(call, "Position 1: ", region.pos1)?;
        describe_position(call, "Position 2: ", region.pos2)?;
        region
    };
    call.info(format!("Size: {}", r.size()))?;
    let distance = r.pos2.distance(r.pos1);
    call.info(format!("Cuboid distance: {distance:?}"))?;
    call.info(format!("# of blocks: {}", r.volume()))
}

fn chunk_pos(p: Point) -> Point {
    Point::new(p.x >> 4, p.y >> 8, p.z >> 4)
}

pub(super) fn chunk(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let coordinate = args
        .next()
        .map(|s| coordinates(s, "[coordinates]"))
        .transpose()?;
    args.finish()?;
    let (min, max) = if args.flag('s') {
        let region = call.region()?;
        let min = chunk_pos(region.min());
        let max = chunk_pos(region.max());
        call.info(format!("Chunks selected: {min} - {max}"))?;
        (min, max)
    } else {
        let chunk = match coordinate {
            Some(p) if args.flag('c') => p,
            Some(p) => chunk_pos(p),
            None => chunk_pos(Point::floor(call.pos)),
        };
        call.info(format!(
            "Chunk selected: {}, {}, {}",
            chunk.x, chunk.y, chunk.z
        ))?;
        (chunk, chunk)
    };
    let section = Point::new(16, 256, 16);
    let region = CuboidRegion::new(
        min.scale(section),
        max.scale(section) + Point::new(15, 255, 15),
    );
    call.state.selector.select(region.bounded(call.pos));
    Ok(())
}

pub(super) fn adjust(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let mut region = call.region()?;
    let before = region.volume();
    let vertical = call.literal == "/expand" && args.peek() == Some("vert");
    if vertical {
        args.next();
        args.finish()?;
        let height = call.pos.max_y - call.pos.min_y;
        region.resize(Point::UP * height, false);
        region.resize(-Point::UP * height, false);
    } else {
        let amount = integer(args.required("<amount>")?, "<amount>")?;
        match call.literal {
            "/outset" | "/inset" => {
                let xz = if args.flag('v') { 0 } else { amount };
                let y = if args.flag('h') { 0 } else { amount };
                let delta = Point::new(xz, y, xz);
                let contract = call.literal == "/inset";
                region.resize(delta, contract);
                region.resize(-delta, contract);
            }
            "/shift" => region = region.translate(direction(args.next(), call.pos)? * amount),
            _ => {
                let reverse = if args
                    .peek()
                    .is_some_and(|s| crate::util::numbers::integer(s).is_some())
                {
                    args.integer("[reverseAmount]", 0)?
                } else {
                    0
                };
                let dir = direction(args.next(), call.pos)?;
                let contract = call.literal == "/contract";
                region.resize(dir * amount, contract);
                region.resize(-dir * reverse, contract);
            }
        }
        args.finish()?;
    }
    region = region.bounded(call.pos);
    let diff = region.volume().abs_diff(before);
    call.state.selector.select(region);
    match call.literal {
        "/expand" if vertical => {
            call.info(format!("Region expanded {diff} blocks (top-to-bottom)."))
        }
        "/expand" => call.info(format!("Region expanded {diff} blocks")),
        "/contract" => call.info(format!("Region contracted {diff} blocks.")),
        "/shift" => call.info("Region shifted."),
        "/outset" => call.info("Region outset."),
        _ => call.info("Region inset."),
    }
}

pub(super) fn count(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let mut mask = call.mask(args.required("<mask>")?, "<mask>")?;
    args.finish()?;
    let region = call.region()?;
    let mut count = 0usize;
    for state in edit_session::read(call.source, region)? {
        count += usize::from(mask.test(&mut call.state.blocks, call.source, state)?);
    }
    call.info(format!("Counted: {count}"))
}

pub(super) fn distribution(call: &mut Call, args: &mut Arguments) -> Result<()> {
    args.finish()?;
    let region = call.region()?;
    let mut mask = args
        .option('m')
        .map(|spec| call.mask(spec, "[-m <sourceMask>]"))
        .transpose()?;
    let mut histogram = BTreeMap::<String, usize>::new();
    let mut total = 0;
    for state in edit_session::read(call.source, region)? {
        if let Some(filter) = &mut mask
            && !filter.test(&mut call.state.blocks, call.source, state)?
        {
            continue;
        }
        let info = call.state.blocks.info(call.source, state)?;
        let id = if args.flag('d') {
            &info.name
        } else {
            split_state(&info.name).0
        };
        *histogram.entry(id.to_owned()).or_default() += 1;
        total += 1;
    }
    let mut rows: Vec<_> = histogram.into_iter().collect();
    rows.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    let mut lines = Vec::new();
    for (id, count) in rows {
        let pct = 100. * count as f64 / total as f64;
        let name = id
            .trim_start_matches("minecraft:")
            .split('_')
            .map(|s| {
                let mut chars = s.chars();
                match chars.next() {
                    Some(c) => format!("{}{}", c.to_uppercase(), chars.as_str()),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        lines.push((format!("{pct:.3}%  "), format!("{count}  "), name, id));
    }
    let total = total.to_string();
    let rule = rich("-------------", YELLOW).strikethrough();
    let mut parts = vec![
        rule,
        rich(" ", PURPLE),
        rich("Block Distribution", PURPLE),
        rich(" ", PURPLE),
        rule,
        rich("\n", PURPLE),
        rich("Total Block Count: ", GRAY),
        rich(&total, GRAY),
    ];
    for (percent, count, name, id) in &lines {
        parts.extend([
            rich("\n", PURPLE),
            rich(percent, GOLD),
            rich(count, YELLOW),
            rich(name, PURPLE).hover(id, Some(GRAY)),
        ]);
    }
    call.source.reply_rich(&parts)?;
    Ok(())
}

pub(super) fn global_mask(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let mask = args.next().map(|s| call.mask(s, "[mask]")).transpose()?;
    args.finish()?;
    call.state.mask = mask;
    call.info(if call.state.mask.is_some() {
        "Global mask set."
    } else {
        "Global mask disabled."
    })
}

fn place(call: &mut Call, requested: Placement) -> Result<()> {
    let actor = call.is_player.then(|| Point::floor(call.pos));
    let resolved = requested
        .resolve(actor)
        .ok_or_else(|| Error::message("Cannot toggle placing in this context."))?;
    call.state.set_placement(resolved);
    call.info(resolved.info())
}

pub(super) fn toggle_place(call: &mut Call, args: &mut Arguments) -> Result<()> {
    args.finish()?;
    let kind = if call.state.is_place_at_pos1() {
        PlacementType::Player
    } else {
        PlacementType::Pos1
    };
    place(
        call,
        Placement {
            kind,
            offset: Point::ZERO,
        },
    )
}

pub(super) const PLACEMENT_TYPES: &[&str] = &["world", "player", "here", "pos1", "min", "max"];

pub(super) fn placement(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let input = args.required("<placementType>")?;
    let kind = match input.to_ascii_lowercase().as_str() {
        "world" => PlacementType::World,
        "player" => PlacementType::Player,
        "here" => PlacementType::Here,
        "pos1" => PlacementType::Pos1,
        "min" => PlacementType::Min,
        "max" => PlacementType::Max,
        _ => {
            return Err(Error::invalid(
                "<placementType>",
                format!("Not a valid argument: {input}"),
                crate::Expected::Choices(PLACEMENT_TYPES),
            ));
        }
    };
    let multiplier = match args.peek().and_then(crate::util::numbers::integer) {
        Some(multiplier) => {
            args.next();
            multiplier
        }
        None => 1,
    };
    let offset = match args.next() {
        None => Point::ZERO,
        Some(value) => direction(Some(value), call.pos)
            .or_else(|_| coordinates(value, "[offset]"))
            .map_err(|_| {
                Error::invalid(
                    "[offset]",
                    format!("Unknown direction: {value}"),
                    crate::Expected::Alternatives(&[
                        "`me` to use facing direction, or any direction",
                        "any block vector in the form x,y,z",
                    ]),
                )
            })?,
    }
    .wrapping_mul(multiplier);
    args.finish()?;
    place(call, Placement { kind, offset })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negative_chunks_use_floor_division_on_all_axes() {
        assert_eq!(chunk_pos(Point::new(-1, -1, -17)), Point::new(-1, -1, -2));
    }
}
