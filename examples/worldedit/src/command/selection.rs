// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! SelectionCommands, ExpandCommands and the actor's placement settings.
pub(super) mod positions;
use super::{
    Arguments, Call,
    arguments::{chunk_coordinates, coordinates, direction, integer},
    feedback::{GOLD, GRAY, PURPLE, YELLOW, rich, span},
};
use crate::local_session::{Placement, PlacementType};
use crate::regions::{Selection, SelectionMode, round::Kind};
use crate::{Error, Result, edit_session, math::BlockVector3 as Point, regions::CuboidRegion};
use fabric::server::{
    chat::{Click, RichSpan},
    commands::Position,
};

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
            call.state.selector.convert(mode, call.pos)?;
            call.info(mode.message())?;
            if args.flag('d') {
                let code = match mode {
                    crate::regions::SelectionMode::Cuboid => "CUBOID",
                    crate::regions::SelectionMode::Extend => "EXTENDING_CUBOID",
                    SelectionMode::Convex => "CONVEX_POLYHEDRON",
                    SelectionMode::Polygon { .. } => "POLYGON",
                    SelectionMode::Round(Kind::Sphere) => "SPHERE",
                    SelectionMode::Round(Kind::Ellipsoid) => "ELLIPSOID",
                    SelectionMode::Round(Kind::Cylinder) => "CYLINDER",
                };
                call.source.reply_styled(&[
                    span("Your default region selector is now ", PURPLE),
                    span(code, PURPLE),
                    span(".", PURPLE),
                ])?;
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

fn describe_position(call: &mut Call, selection: &Selection) -> Result<()> {
    if let Some((vertices, faces)) = selection.hull_counts() {
        call.info(format!("Vertices: {vertices}"))?;
        return call.info(format!("Triangles: {faces}"));
    }
    if let Some(n) = selection.polygon_count() {
        return call.info(format!("# points: {n}"));
    }
    if let Some(shape) = selection.round {
        let [x, y, z] = shape.center();
        copy_point(
            call,
            "Center: ",
            shape.describe_center(),
            format!("{x:?},{y:?},{z:?}"),
        )?;
        let label = if shape.kind == Kind::Cylinder {
            "Radius: "
        } else {
            "X/Y/Z Radius: "
        };
        call.source
            .reply_rich(&[rich(label, PURPLE), rich(&shape.describe_radius(), PURPLE)])?;
    } else {
        let region = selection.bounds;
        for (label, point) in [("Position 1: ", region.pos1), ("Position 2: ", region.pos2)] {
            copy_point(
                call,
                label,
                point.to_string(),
                format!("{},{},{}", point.x, point.y, point.z),
            )?;
        }
    }
    Ok(())
}

fn copy_point(call: &mut Call, label: &str, point: String, copied: String) -> Result<()> {
    call.source.reply_rich(&[
        rich(label, PURPLE),
        rich(&point, PURPLE)
            .hover("Click to copy", None)
            .click(Click::Copy(&copied)),
    ])?;
    Ok(())
}

pub(super) fn size(call: &mut Call, args: &mut Arguments) -> Result<()> {
    args.finish()?;
    let selection = if args.flag('c') {
        let clip = super::clipboard::holder(call)?;
        call.info(format!("Offset: {}", clip.data.origin))?;
        clip.data.selection.clone()
    } else {
        let selection = call.selection()?;
        let name = if selection.hull_counts().is_some() {
            "Convex Polyhedron"
        } else if selection.polygon_count().is_some() {
            "2Dx1D polygon"
        } else {
            selection.round.map_or("cuboid", |shape| shape.kind.name())
        };
        call.info(format!("Type: {name}"))?;
        describe_position(call, &selection)?;
        selection
    };
    let r = selection.bounds;
    call.info(format!("Size: {}", selection.reported_size()))?;
    let distance = r.pos2.distance(r.pos1);
    call.info(format!("Cuboid distance: {distance:?}"))?;
    call.info(format!("# of blocks: {}", selection.volume()))
}

fn chunk_pos(p: Point) -> Point {
    Point::new(p.x >> 4, p.y >> 8, p.z >> 4)
}

fn chunk_range(bounds: CuboidRegion, pos: Position) -> (Point, Point) {
    let clamped = |p| {
        let q = chunk_pos(p);
        Point::new(q.x, q.y.clamp(pos.min_y >> 8, pos.max_y >> 8), q.z)
    };
    (clamped(bounds.min()), clamped(bounds.max()))
}

fn chunk_bounds(min: Point, max: Point) -> CuboidRegion {
    // ChunkStore uses Java int shifts, including for explicit -c coordinates.
    let start = |p: Point| Point::new(p.x << 4, p.y << 8, p.z << 4);
    CuboidRegion::new(start(min), start(max) + Point::new(15, 255, 15))
}

pub(super) fn chunk(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let coordinate = args.next().map(chunk_coordinates).transpose()?;
    args.finish()?;
    call.require_world()?;
    let (min, max) = if args.flag('s') {
        let (min, max) = chunk_range(call.selection()?.bounds, call.pos);
        call.info(format!("Chunks selected: {min} - {max}"))?;
        (min, max)
    } else {
        let chunk = match coordinate {
            Some(p) if args.flag('c') => p,
            Some(p) => chunk_pos(p),
            None if call.is_player => chunk_pos(Point::floor(call.pos)),
            None => return Err(Error::message("A player or coordinates are required.")),
        };
        call.info(format!(
            "Chunk selected: {}, {}, {}",
            chunk.x, chunk.y, chunk.z
        ))?;
        (chunk, chunk)
    };
    call.state.selector.clear();
    call.state
        .selector
        .select(chunk_bounds(min, max).bounded(call.pos));
    Ok(())
}

// Piston resolves the optional vert child or converts the remaining arguments
// before the command asks for a selection.
fn adjustments(
    literal: &str,
    args: &mut Arguments,
    pos: Position,
    is_player: bool,
) -> Result<Vec<[Point; 2]>> {
    let deltas = if literal == "/expand" && args.peek() == Some("vert") {
        args.next();
        args.usage = Some("vert");
        let delta = Point::UP * (pos.max_y - pos.min_y);
        vec![[delta, -delta]]
    } else {
        let raw = args.required("<amount>")?;
        if raw.is_empty() {
            return Err(Error::usage("Not enough arguments."));
        }
        let amount = integer(raw, "<amount>")?;
        if matches!(literal, "/outset" | "/inset") {
            let xz = if args.flag('v') { 0 } else { amount };
            let y = if args.flag('h') { 0 } else { amount };
            let delta = Point::new(xz, y, xz);
            vec![[delta, -delta]]
        } else {
            let reverse = if literal == "/shift" {
                0
            } else {
                args.optional_integer(0)
            };
            direction::changes(
                args.next().unwrap_or("me"),
                is_player.then_some(pos),
                amount,
                reverse,
            )?
        }
    };
    args.finish()?;
    Ok(deltas)
}

pub(super) fn adjust(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let vertical = call.literal == "/expand" && args.peek() == Some("vert");
    let deltas = adjustments(call.literal, args, call.pos, call.is_player)?;
    call.require_world()?;
    if call.literal == "/shift" {
        for [delta, _] in deltas {
            call.state.selector.shift(delta, call.pos)?;
        }
        return call.info("Region shifted.");
    }
    let contract = matches!(call.literal, "/inset" | "/contract");
    let diff = call.state.selector.resize(&deltas, contract, call.pos)?;
    match call.literal {
        "/expand" if vertical => {
            call.info(format!("Region expanded {diff} blocks (top-to-bottom)."))
        }
        "/expand" => call.info(format!("Region expanded {diff} blocks")),
        "/contract" => call.info(format!("Region contracted {diff} blocks.")),
        "/outset" => call.info("Region outset."),
        _ => call.info("Region inset."),
    }
}

// The supported masks are predicates of the observed block state. A
// single pass gives the same six extrema as SelectionCommands.trim while
// keeping the JNI reads tiled and respecting the original region shape.
fn include(bounds: &mut Option<CuboidRegion>, point: Point) {
    let region = bounds.get_or_insert(CuboidRegion::new(point, point));
    region.pos1 = region.pos1.min(point);
    region.pos2 = region.pos2.max(point);
}

pub(super) fn trim(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let mut mask = call.mask(args.next().unwrap_or("#existing"), "[mask]")?;
    args.finish()?;
    let selection = call.selection()?;
    let region = selection.bounds;
    region.checked_len()?;
    let mut bounds = None;
    for tile in region.tiles() {
        let batch = CuboidRegion::new(tile.min.into(), tile.max.into());
        for (point, raw) in batch.points().zip(call.source.snapshot(tile)?) {
            if !selection.contains(point) {
                continue;
            }
            let Some(state) = super::StateId::from_raw(raw) else {
                continue;
            };
            if mask.test(&mut call.state.blocks, call.source, state)? {
                include(&mut bounds, point);
            }
        }
    }
    let Some(bounds) = bounds else {
        return Err(Error::message("No blocks matched the trim mask."));
    };
    // Selector::select retains extending cuboids and replaces other shapes.
    call.state.selector.select(bounds);
    call.info("Region trimmed.")
}

#[test]
fn trim_extrema_need_not_be_selected_points() {
    let mut bounds = None;
    let first = Point::new(-6, 3, 4);
    include(&mut bounds, first);
    assert_eq!(bounds, Some(CuboidRegion::new(first, first)));
    include(&mut bounds, Point::new(9, 0, 2));
    include(&mut bounds, Point::new(1, 18, 6));
    assert_eq!(
        bounds,
        Some(CuboidRegion::new(
            Point::new(-6, 0, 2),
            Point::new(9, 18, 6)
        ))
    );
}

pub(super) fn count(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let mut mask = call.mask(args.required("<mask>")?, "<mask>")?;
    args.finish()?;
    let selection = call.selection()?;
    let region = selection.bounds;
    let mut count = 0usize;
    for (point, state) in region
        .points()
        .zip(edit_session::read(call.source, region)?)
    {
        if !selection.contains(point) {
            continue;
        }
        count += usize::from(mask.test(&mut call.state.blocks, call.source, state)?);
    }
    call.info(format!("Counted: {count}"))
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
        Some(value) => direction::offset(value, call.is_player.then_some(call.pos))?,
    }
    .wrapping_mul(multiplier);
    args.finish()?;
    place(call, Placement { kind, offset })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expand_converts_empty_fields_before_the_selection_and_preserves_child_usage() {
        let pos = Position {
            x: 0.,
            y: 0.,
            z: 0.,
            pitch: 0.,
            yaw: 0.,
            min_y: -64,
            max_y: 319,
        };
        for (words, expected, usage) in [
            (&["", "north"][..], "Not enough arguments.", None),
            (&["1", ""], "Not enough arguments.", None),
            (&["1", "2", ""], "Not enough arguments.", None),
            (&["1", "", "south"], "Not enough arguments.", None),
            (&["3", "1", "", "bad"], "Not enough arguments.", None),
            (&["2", "2", "north", ""], "Too many arguments.", None),
            (&["vert", ""], "Too many arguments.", Some("vert")),
        ] {
            let mut args = Arguments::parse(words.iter().copied(), Default::default()).unwrap();
            let err = adjustments("/expand", &mut args, pos, true).unwrap_err();
            assert!(
                matches!(err, Error::Usage(msg) if msg == expected),
                "{words:?}"
            );
            assert_eq!(args.usage, usage, "{words:?}");
        }
        for (words, expected) in [
            (&["vert"][..], [Point::UP * 383, -Point::UP * 383]),
            (&["3", "up"], [Point::UP * 3, Point::ZERO]),
            (&["2", "3", "east"], [Point::EAST * 2, -Point::EAST * 3]),
        ] {
            let mut args = Arguments::parse(words.iter().copied(), Default::default()).unwrap();
            assert_eq!(
                adjustments("/expand", &mut args, pos, true).unwrap(),
                [expected]
            );
        }
    }

    #[test]
    fn grouped_resize_clips_per_direction_and_reports_signed_volume() {
        let pos = Position {
            x: 0.,
            y: 0.,
            z: 0.,
            yaw: 0.,
            pitch: 0.,
            min_y: -64,
            max_y: 319,
        };
        let start = CuboidRegion::new(Point::UP * 317, Point::UP * 318);
        let mut args = Arguments::parse(["3", "up,down,u"], Default::default()).unwrap();
        let deltas = adjustments("/expand", &mut args, pos, false).unwrap();
        let mut selector = crate::regions::Selector::default();
        selector.select(start);
        let count = selector.resize(&deltas, false, pos).unwrap();
        let changed = selector.region().unwrap();
        assert_eq!((changed.min().y, changed.max().y, count), (314, 319, 4));
        let mut args = Arguments::parse(["3", "up"], Default::default()).unwrap();
        let deltas = adjustments("/contract", &mut args, pos, false).unwrap();
        selector.select(CuboidRegion::new(Point::ZERO, Point::UP));
        let count = selector.resize(&deltas, true, pos).unwrap();
        assert_eq!(count, -1);
        let mut args = Arguments::parse(["2", "2", "west"], Default::default()).unwrap();
        assert!(
            matches!(adjustments("/shift", &mut args, pos, true), Err(Error::Invalid { arg,.. }) if arg=="[direction]")
        );
    }

    #[test]
    fn expanded_chunks_clip_vertical_coordinates_and_wrap_explicit_ids() {
        let pos = Position {
            x: 0.,
            y: 0.,
            z: 0.,
            yaw: 0.,
            pitch: 0.,
            min_y: -64,
            max_y: 319,
        };
        let min = Point::new(-1, -1, -2);
        let max = Point::new(1, 1, 0);
        let bounds = CuboidRegion::new(Point::new(30, 700, 12), Point::new(-1, -400, -17));
        assert_eq!(chunk_range(bounds, pos), (min, max));
        let selection = chunk_bounds(min, max).bounded(pos);
        assert_eq!(selection.min(), Point::new(-16, -64, -32));
        assert_eq!(selection.max(), Point::new(31, 319, 15));
        let id = Point::new(i32::MAX, i32::MIN, -1);
        let region = chunk_bounds(id, id);
        assert_eq!(region.min(), Point::new(-16, 0, -16));
        assert_eq!(region.max(), Point::new(-1, 255, -1));
    }

    #[test]
    fn negative_chunks_use_floor_division_on_all_axes() {
        assert_eq!(chunk_pos(Point::new(-1, -1, -17)), Point::new(-1, -1, -2));
    }
}
