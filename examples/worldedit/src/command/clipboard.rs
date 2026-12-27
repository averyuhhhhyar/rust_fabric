// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! ClipboardCommands and the buffered overlapping copies used by RegionCommands.
mod movement;
use super::{
    Arguments, Call, CuboidRegion, Position,
    arguments::{FlagRules, direction, double, integer},
};
use crate::{
    Error, Result,
    extent::clipboard::{BlockArrayClipboard, ClipboardHolder, Filter},
    function::Pattern,
    math::{BlockVector3 as Point, transform::Transform},
    regions::{Selection, round::Kind},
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
            .map(|spec| call.mask_at(spec, mask_label(paste)))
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
            filter.mask = Some(call.mask_at(value, mask_label(pasting))?);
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

/// ClipboardCommands checks the entire bounding box, before considering
/// masks or the region's actual volume. Equality already exceeds the limit.
fn check_clipboard(region: CuboidRegion, limit: i32) -> Result<()> {
    if limit >= 0 && region.volume() >= limit as u64 {
        return Err(Error::ChangeLimit(limit));
    }
    Ok(())
}

fn copy_selection(call: &mut Call) -> Result<Selection> {
    let selection = call.selection()?;
    check_clipboard(
        selection.bounds,
        crate::edit_session::change_limit(call.source, call.state)?,
    )?;
    Ok(selection)
}

// EditSession.moveRegion requires FlatRegion when copying biomes.
// Stacking does not have this restriction.
fn permits_biome_move(selection: &Selection) -> bool {
    selection.is_cuboid()
        || selection.polygon_count().is_some()
        || selection
            .round
            .is_some_and(|shape| shape.kind == Kind::Cylinder)
}

fn copy_cut(
    call: &mut Call,
    args: &Arguments,
    filter: Filter,
    mut leave: Option<Pattern>,
) -> Result<()> {
    let selection = copy_selection(call)?;
    let origin = call.origin()?;
    let mut data = BlockArrayClipboard::capture(call.source, selection, origin)?;
    let palette = data.palette(
        call.source,
        &mut call.state.blocks,
        Transform::default(),
        filter,
    )?;
    // A cut must retain every cleared source cell, even if the
    // upstream clipboard clone would reject a fourth-vertex cell.
    let visible = data.selection.copy_constraint();
    let destructive = leave.is_some();
    let accepts = |point| destructive || visible(point);
    let biomes = if args.flag('b') {
        data.copy_biomes(call.source, destructive.then_some(&palette), accepts)?
    } else {
        0
    };
    let captured = if args.flag('e') {
        crate::extent::entities::capture(call.source, &data.selection, leave.is_some())?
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
    if !destructive {
        call.state.trace.copied();
    }
    let count = data.copy_blocks(&palette, call.block("air")?, accepts);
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
        let palette = data.paste_palette(call.source, &mut call.state.blocks, transform, filter)?;
        call.edit(|edit| {
            (count, biomes) =
                data.paste_with_biomes(edit, &palette, to, transform, 0., args.flag('b'))?;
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

struct CopyPlan {
    copies: i32,
    stride: Point,
    shift: Point,
}

/// Check both multiplications and the final endpoints before capture.
/// Each axis advances monotonically, so this also covers intermediate copies.
fn copy_plan(
    region: CuboidRegion,
    direction: Point,
    count: i32,
    moving: bool,
    block_units: bool,
    pos: Position,
) -> Result<CopyPlan> {
    let large = || Error::message("Too many blocks in the operation.");
    let cells = region.checked_len()?;
    let size = region.size();
    let stride = if moving || block_units {
        direction
    } else {
        Point::new(
            direction.x.checked_mul(size.x).ok_or_else(large)?,
            direction.y.checked_mul(size.y).ok_or_else(large)?,
            direction.z.checked_mul(size.z).ok_or_else(large)?,
        )
    };
    if !moving && overlaps(size, stride) {
        return Err(Error::message(
            "Stack offset must not collide with the region when using block units",
        ));
    }
    let copies = if moving { 1 } else { count };
    if cells.saturating_mul(copies as usize) > 16 * 1024 * 1024 {
        return Err(large());
    }
    let (a, b) = (region.min(), region.max());
    let axis = |step: i32, min: i32, max: i32| -> Result<i32> {
        let delta = step.checked_mul(count).ok_or_else(large)?;
        min.checked_add(delta).ok_or_else(large)?;
        max.checked_add(delta).ok_or_else(large)?;
        Ok(delta)
    };
    let shift = Point::new(
        axis(stride.x, a.x, b.x)?,
        axis(stride.y, a.y, b.y)?,
        axis(stride.z, a.z, b.z)?,
    );
    if moving {
        // A move replaces source blocks even when a destination is
        // skipped. Refuse a box wholly outside the world. The nearest
        // point to an interior world coordinate tests intersection on
        // all axes without excluding partially clipped or masked moves.
        let nearest = Point::new(0, pos.min_y, 0).max(a + shift).min(b + shift);
        if !nearest.in_world(pos) {
            return Err(Error::message("Outside the world."));
        }
    }
    Ok(CopyPlan {
        copies,
        stride: if moving { shift } else { stride },
        shift,
    })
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
    if moving && args.flag('b') && !permits_biome_move(&selection) {
        return super::feedback::illegal_argument(
            call.source,
            "can't copy biomes from non-flat region",
        );
    }
    let region = selection.bounds;
    let CopyPlan {
        copies,
        stride,
        shift,
    } = copy_plan(region, direction, count, moving, args.flag('r'), call.pos)?;
    if args.flag('s') {
        // The selector is updated only after the paste succeeds. Reject
        // a split coordinate range before capturing or moving any blocks.
        selection.check_shift(shift)?;
    }
    // Capture first, preserving the source when it overlaps a destination.
    let origin = region.min();
    let mut data = BlockArrayClipboard::capture(call.source, selection, origin)?;
    if args.flag('b') {
        data.capture_biomes(call.source, None)?;
    }
    if args.flag('e') {
        data.occupants = crate::extent::entities::capture(call.source, &data.selection, moving)?;
        crate::extent::entities::check_repetitions(&data.occupants, copies as usize)?;
    }
    let transform = Transform::default();
    let palette = data.palette(call.source, &mut call.state.blocks, transform, filter)?;
    let mut changed = 0;
    call.edit(|edit| {
        for n in 1..=copies {
            let to = origin + stride * n;
            changed += movement::apply(edit, &data, &palette, stride * n, replace.as_mut())?;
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
        call.state.selector.shift(shift, call.pos)?;
    }
    if moving {
        call.info(format!("{changed} blocks moved."))
    } else {
        call.info(format!("{changed} blocks changed. Undo with //undo"))
    }
}

pub(super) fn revolve(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let count = integer(args.required("<pasteCount>")?, "<pasteCount>")?;
    let filter = filter(call, args, false)?;
    args.finish()?;
    let selection = copy_selection(call)?;
    if count < 2 {
        return Err(Error::message("Paste count must be at least 2."));
    }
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
        data.occupants = crate::extent::entities::capture(call.source, &data.selection, false)?;
        crate::extent::entities::check_repetitions(&data.occupants, (count - 1) as usize)?;
    }
    let selected = data.palette(
        call.source,
        &mut call.state.blocks,
        Transform::default(),
        filter,
    )?;
    data.clear_unselected(&selected, call.block("air")?);
    let sign = if args.flag('r') { -1. } else { 1. };
    call.edit(|edit| {
        for i in 1..count {
            let angle = sign * f64::from(360i32.wrapping_mul(i)) / f64::from(count);
            let transform = Transform::default().rotate(angle, 0., 0.);
            let (source, blocks) = edit.registry();
            let palette = data.palette(
                source,
                blocks,
                transform,
                Filter {
                    ignore_air: true,
                    ignore_void: false,
                    mask: None,
                },
            )?;
            data.paste_with_biomes(edit, &palette, origin, transform, 0.5, args.flag('b'))?;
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
    fn clipboard_limit_rejects_equality_and_uses_bounds_not_shape_or_mask() {
        let region = CuboidRegion::new(Point::new(1, 3, 2), Point::new(0, 2, 0));
        for n in [0, 1, 11, 12] {
            assert!(matches!(check_clipboard(region,n),Err(Error::ChangeLimit(m)) if m==n));
        }
        for n in [-1, 13, i32::MAX] {
            check_clipboard(region, n).unwrap();
        }
    }

    #[test]
    fn only_flat_regions_can_move_biomes() {
        use crate::regions::{SelectionMode, Selector};
        for (name, ok) in [
            ("cuboid", true),
            ("extend", true),
            ("poly", true),
            ("polyextend", true),
            ("cyl", true),
            ("ellipsoid", false),
            ("sphere", false),
            ("convex", false),
        ] {
            let mut s = Selector::default();
            s.switch(SelectionMode::parse(name).unwrap());
            s.update(false, Point::ZERO);
            for p in [Point::EAST, Point::SOUTH, Point::UP] {
                s.update(true, p);
            }
            assert_eq!(permits_biome_move(&s.selection().unwrap()), ok, "{name}");
        }
    }

    #[test]
    fn stack_requires_clearance_along_at_least_one_axis() {
        let size = Point::new(5, 3, 5);
        assert!(overlaps(size, Point::EAST));
        assert!(overlaps(size, Point::new(-4, 2, 4)));
        assert!(!overlaps(size, Point::new(-5, 2, 0)));
        assert!(!overlaps(size, Point::new(1, -3, 1)));
        assert!(!overlaps(size, Point::new(0, 1, 5)));
    }

    fn world() -> Position {
        Position {
            x: 0.,
            y: 0.,
            z: 0.,
            yaw: 0.,
            pitch: 0.,
            min_y: -64,
            max_y: 319,
        }
    }

    #[test]
    fn moving_only_partly_across_build_height_keeps_the_original_destination() {
        for (start, step) in [(318, Point::UP), (-63, -Point::UP)] {
            let a = Point::new(25, start, 27);
            let region = CuboidRegion::new(a + step, a);
            let plan = copy_plan(region, step, 1, true, false, world()).unwrap();
            assert_eq!((plan.copies, plan.stride, plan.shift), (1, step, step));
            assert!((a + plan.shift).in_world(world()));
            assert!(!(a + step + plan.shift).in_world(world()));
            let error = copy_plan(region, step, 2, true, false, world());
            assert!(matches!(error,Err(Error::User(s)) if s=="Outside the world."));
            let stack = copy_plan(region, step, 3, false, false, world()).unwrap();
            assert_eq!(
                (stack.copies, stack.stride, stack.shift),
                (3, step * 2, step * 6)
            );
        }
    }

    #[test]
    fn unsafe_move_and_stack_arithmetic_fails_before_copying() {
        let region = CuboidRegion::new(Point::new(-1, 0, 0), Point::new(1, 0, 0));
        for step in [Point::new(i32::MIN, 2, 0), Point::new(i32::MAX, 2, 0)] {
            for (moving, block_units, count) in [
                (true, false, 1),
                (true, false, 2),
                (false, true, 1),
                (false, true, 2),
                (false, false, 1),
            ] {
                let result = copy_plan(region, step, count, moving, block_units, world());
                assert!(
                    matches!(result,Err(Error::User(s)) if s=="Too many blocks in the operation.")
                );
            }
        }
        // Both negative strides and negative coordinates remain valid.
        let plan = copy_plan(region, -Point::EAST, 5, false, false, world()).unwrap();
        assert_eq!(plan.stride, -Point::EAST * 3);
        assert_eq!(plan.shift, -Point::EAST * 15);
        let step = Point::EAST * 29_999_999;
        let left = CuboidRegion::new(-step, -step);
        let plan = copy_plan(left, step, 2, true, false, world()).unwrap();
        assert_eq!(plan.shift, step * 2);
        assert_eq!(plan.stride, plan.shift);
        assert!(copy_plan(left, -Point::EAST, 2, true, false, world()).is_err());
    }
}
