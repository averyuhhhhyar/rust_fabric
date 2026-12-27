// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! ClipboardCommands and the buffered overlapping copies used by RegionCommands.
mod movement;
use super::{
    Arguments, Call,
    arguments::{FlagRules, direction, double, integer},
};
use crate::{
    Error, Result,
    extent::clipboard::{BlockArrayClipboard, ClipboardHolder, Filter},
    function::Pattern,
    math::{BlockVector3 as Point, transform::Transform},
};

const EMPTY: &str = "Your clipboard is empty. Use //copy first.";

pub(super) fn holder(call: &Call) -> Result<ClipboardHolder> {
    call.state
        .clipboard
        .clone()
        .ok_or_else(|| Error::message(EMPTY))
}

fn status(call: &mut Call, blocks: usize, biomes: usize, occupants: usize) -> Result<()> {
    call.info(format!("{blocks} blocks affected"))?;
    call.info(format!("{biomes} biomes affected"))?;
    call.info(format!("{occupants} entities affected"))
}

fn mask_label(paste: bool) -> &'static str {
    if paste {
        "[-m <sourceMask>]"
    } else {
        "[-m <mask>]"
    }
}

pub(super) fn filter(call: &mut Call, args: &Arguments, paste: bool) -> Result<Filter> {
    Ok(Filter {
        mask: args
            .option('m')
            .map(|spec| call.mask(spec, mask_label(paste)))
            .transpose()?,
        ignore_air: args.flag('a'),
        ignore_void: paste && !args.flag('v'),
    })
}

fn replacement(call: &mut Call, args: &mut Arguments, name: &str) -> Result<Pattern> {
    let input = args.next().unwrap_or("air");
    call.parse_pattern(input, name)
}

fn overlaps(size: Point, offset: Point) -> bool {
    offset.x.wrapping_abs() < size.x
        && offset.y.wrapping_abs() < size.y
        && offset.z.wrapping_abs() < size.z
}

pub(super) fn transfer(
    call: &mut Call,
    tokens: &mut dyn Iterator<Item = &str>,
    rules: FlagRules,
) -> Result<()> {
    let cut = call.literal == "/cut";
    let pasting = call.literal == "/paste";
    let mut filter = Filter::default();
    let mut leave = None;
    let args = Arguments::parse_ordered(tokens, rules, usize::from(cut), |flag, value| {
        if flag.is_some() {
            filter.mask = Some(call.mask(value, mask_label(pasting))?);
        } else {
            leave = Some(call.parse_pattern(value, "[leavePattern]")?);
        }
        Ok(())
    })?;
    if pasting {
        filter.ignore_air = args.flag('a');
        filter.ignore_void = !args.flag('v');
        return paste(call, &args, filter);
    }
    if cut && leave.is_none() {
        leave = Some(call.parse_pattern("air", "[leavePattern]")?);
    }
    copy_cut(call, &args, filter, leave)
}

fn copy_cut(
    call: &mut Call,
    args: &Arguments,
    filter: Filter,
    mut leave: Option<Pattern>,
) -> Result<()> {
    let selection = call.selection()?;
    let origin = call.origin()?;
    let mut data = BlockArrayClipboard::capture(call.source, selection, origin)?;
    let palette = data.palette(
        call.source,
        &mut call.state.blocks,
        Transform::default(),
        filter,
    )?;
    let biomes = if args.flag('b') {
        data.capture_biomes(call.source, leave.is_some().then_some(&palette))?
    } else {
        0
    };
    let captured = if args.flag('e') {
        crate::extent::entities::capture(call.source, &data.selection)?
    } else {
        Vec::new()
    };
    data.occupants = crate::extent::entities::copied(&captured, data.selection.bounds.min())?;
    let occupants = data.occupants.len();
    if let Some(pattern) = &mut leave {
        call.edit(|edit| {
            for (_, p, state) in data.selected(&palette) {
                edit.set_pattern(p, pattern, Some(state))?;
            }
            if occupants != 0 {
                edit.occupants(crate::extent::entities::Changes::cut(&captured))?;
            }
            Ok(())
        })?;
    }
    let count = data.clear_unselected(&palette, call.block("air")?);
    call.state.clipboard = Some(data.into());
    status(call, count, biomes, occupants)
}

fn paste(call: &mut Call, args: &Arguments, filter: Filter) -> Result<()> {
    let ClipboardHolder { data, transform } = holder(call)?;
    let to = if args.flag('o') {
        data.origin
    } else {
        call.origin()?
    };
    let only_select = args.flag('n');
    let mut occupants = 0;
    let mut count = 0;
    let mut biomes = 0;
    if !only_select {
        let entities = data.entities_for_paste(args.flag('e'))?;
        let palette = data.palette(call.source, &mut call.state.blocks, transform, filter)?;
        call.edit(|edit| {
            count = data.paste(edit, &palette, to, transform, 0.)?;
            if args.flag('b') {
                biomes = data.paste_biomes(edit, to, transform)?;
            }
            if !entities.is_empty() {
                occupants = edit.occupants(crate::extent::entities::Changes::paste(
                    entities,
                    data.origin,
                    to,
                    transform,
                )?)?;
            }
            Ok(())
        })?;
    }
    if only_select || args.flag('s') {
        call.state
            .selector
            .select(data.transformed_region(to, transform));
    }
    if only_select {
        call.info("Selected clipboard paste region.")
    } else {
        call.info(format!("The clipboard has been pasted at {to}"))?;
        status(call, count, biomes, occupants)
    }
}

pub(super) fn clear(call: &mut Call, args: &mut Arguments) -> Result<()> {
    args.finish()?;
    call.state.clipboard = None;
    call.info("Clipboard cleared.")
}

pub(super) fn rotate(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let angle = |s: &str, name| double(s, name, "any double");
    let y = angle(args.required("<rotateY>")?, "<rotateY>")?;
    let x = angle(args.next().unwrap_or("0"), "[rotateX]")?;
    let z = angle(args.next().unwrap_or("0"), "[rotateZ]")?;
    args.finish()?;
    if [x, y, z].iter().any(|value| (value % 90.).abs() > 0.001) {
        call.source.reply("Note: Interpolation is not yet supported, so angles that are multiples of 90 is recommended.",0xaaaaaa)?;
    }
    let clip = call
        .state
        .clipboard
        .as_mut()
        .ok_or_else(|| Error::message(EMPTY))?;
    clip.transform = clip.transform.rotate(y, x, z);
    call.info("The clipboard copy has been rotated.")
}

pub(super) fn flip(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let dir = direction::parse(
        args.next().unwrap_or("me"),
        call.is_player.then_some(call.pos),
        false,
    )?;
    args.finish()?;
    let clip = call
        .state
        .clipboard
        .as_mut()
        .ok_or_else(|| Error::message(EMPTY))?;
    clip.transform = clip.transform.flip(dir);
    call.info("The clipboard copy has been flipped.")
}

fn move_offset(call: &Call, args: &mut Arguments) -> Result<Point> {
    direction::offset(
        args.next().unwrap_or("forward"),
        call.is_player.then_some(call.pos),
    )
}

pub(super) fn move_stack(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let moving = call.literal == "/move";
    let count = if args
        .peek()
        .is_some_and(|s| crate::util::numbers::integer(s).is_some())
    {
        args.integer(if moving { "[multiplier]" } else { "[count]" }, 1)?
    } else {
        1
    };
    let direction = move_offset(call, args)?;
    let mut replace = if moving {
        Some(replacement(call, args, "[replace]")?)
    } else {
        None
    };
    let filter = filter(call, args, false)?;
    args.finish()?;
    if count < 1 {
        return Err(Error::message(if moving {
            "Multiplier must be >= 1"
        } else {
            "Count must be >= 1"
        }));
    }
    let selection = call.selection()?;
    let region = selection.bounds;
    let offset = if moving || args.flag('r') {
        direction
    } else {
        direction.scale(region.size())
    };
    // EditSession.stackRegionBlockUnits checks the selection bounds,
    // including for non-cuboid regions. Moves can overlap their source.
    if !moving && overlaps(region.size(), offset) {
        return Err(Error::message(
            "Stack offset must not collide with the region when using block units",
        ));
    }
    let copies = if moving { 1 } else { count };
    let stride = if moving { offset * count } else { offset };
    let total = region.checked_len()?.saturating_mul(copies as usize);
    if total > 16 * 1024 * 1024 {
        return Err(Error::message("Too many blocks in the operation."));
    }
    // Capture first, preserving the source when it overlaps a destination.
    let origin = region.min();
    let mut data = BlockArrayClipboard::capture(call.source, selection, origin)?;
    if args.flag('b') {
        data.capture_biomes(call.source, None)?;
    }
    if args.flag('e') {
        data.occupants = crate::extent::entities::capture(call.source, &data.selection)?;
        crate::extent::entities::check_repetitions(&data.occupants, copies as usize)?;
    }
    let transform = Transform::default();
    let palette = data.palette(call.source, &mut call.state.blocks, transform, filter)?;
    let mut changed = 0;
    call.edit(|edit| {
        for n in 1..=copies {
            let to = origin + stride * n;
            changed += if let Some(pattern) = &mut replace {
                movement::apply(edit, &data, &palette, stride, pattern)?
            } else {
                data.paste(edit, &palette, to, transform, 0.)?
            };
            changed += data.paste_biomes(edit, to, transform)?;
            if !data.occupants.is_empty() {
                let added = edit.occupants(crate::extent::entities::Changes::paste(
                    &data.occupants,
                    origin,
                    to,
                    transform,
                )?)?;
                changed += added;
                if moving {
                    // Never remove an original when a spawn failed. The
                    // completed additions are already in this edit's history.
                    if added != data.occupants.len() {
                        return Err(Error::message("Not all clipboard entities could be moved."));
                    }
                    edit.occupants(crate::extent::entities::Changes::cut(&data.occupants))?;
                }
            }
        }
        Ok(())
    })?;
    if args.flag('s') {
        call.state.selector.shift(offset * count, call.pos)?;
    }
    if moving {
        call.info(format!("{changed} blocks moved."))
    } else {
        call.info(format!("{changed} blocks changed. Undo with //undo"))
    }
}

pub(super) fn revolve(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let count = integer(args.required("<pasteCount>")?, "<pasteCount>")?;
    let mut filter = filter(call, args, true)?;
    args.finish()?;
    if count < 2 {
        return Err(Error::message("Paste count must be at least 2."));
    }
    let selection = call.selection()?;
    if selection
        .bounds
        .checked_len()?
        .saturating_mul(count as usize)
        > 16 * 1024 * 1024
    {
        return Err(Error::message("Too many blocks in the operation."));
    }
    let origin = call.origin()?;
    let mut data = BlockArrayClipboard::capture(call.source, selection, origin)?;
    if args.flag('b') {
        data.capture_biomes(call.source, None)?;
    }
    if args.flag('e') {
        data.occupants = crate::extent::entities::capture(call.source, &data.selection)?;
        crate::extent::entities::check_repetitions(&data.occupants, (count - 1) as usize)?;
    }
    filter.ignore_air = true;
    let selected = data.palette(
        call.source,
        &mut call.state.blocks,
        Transform::default(),
        filter,
    )?;
    data.clear_unselected(&selected, call.block("air")?);
    let step = if args.flag('r') { -360. } else { 360. } / f64::from(count);
    call.edit(|edit| {
        for i in 1..count {
            let transform = Transform::default().rotate(step * f64::from(i), 0., 0.);
            let (source, blocks) = edit.registry();
            let palette = data.palette(
                source,
                blocks,
                transform,
                Filter {
                    ignore_air: true,
                    ignore_void: true,
                    mask: None,
                },
            )?;
            data.paste(edit, &palette, origin, transform, 0.5)?;
            data.paste_biomes(edit, origin, transform)?;
            if !data.occupants.is_empty() {
                edit.occupants(crate::extent::entities::Changes::paste(
                    &data.occupants,
                    origin,
                    origin,
                    transform,
                )?)?;
            }
        }
        Ok(())
    })?;
    call.info(format!("The selection has been pasted {count} times."))
}

#[cfg(test)]
mod intersection_tests {
    use super::*;
    #[test]
    fn stack_requires_clearance_along_at_least_one_axis() {
        let size = Point::new(5, 3, 5);
        assert!(overlaps(size, Point::EAST));
        assert!(overlaps(size, Point::new(-4, 2, 4)));
        assert!(!overlaps(size, Point::new(-5, 2, 0)));
        assert!(!overlaps(size, Point::new(1, -3, 1)));
        assert!(!overlaps(size, Point::new(0, 1, 5)));
    }
}
