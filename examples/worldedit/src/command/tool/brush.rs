// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! BrushCommands and ToolUtilCommands. A brush belongs to the held item,
//! and changing its shape preserves the range, destination and trace masks.
mod generator;
mod gravity;
mod heightmap;
mod item;
mod morph;
mod operation;
mod smooth;
mod splatter;
mod stamp;
use super::{block_item_error, player};
use crate::{
    Error, Result,
    command::{
        Arguments, Call,
        arguments::{double, integer},
        feedback::{GRAY, LINK, PRIMARY, rich, span},
        generation, target_block,
    },
    edit_session::EditSession,
    function::{Mask, Pattern, Sample},
    history::BATCH,
    math::BlockVector3 as Point,
};
use fabric::server::{blocks::StateId, chat::Click, player::Hand};
pub(in crate::command) use operation::NAMES as SHAPES;
use operation::{Geometry, Mode, Region};
use std::{cell::RefCell, rc::Rc};

#[derive(Debug)]
enum Shape {
    Butcher(crate::command::entities::Categories),
    Clipboard(Box<stamp::Stamp>),
    Biome(Geometry, bool, fabric::server::biomes::Biome),
    Region(Geometry, Mode),
    Sphere,
    Heightmap(Box<heightmap::Heightmap>),
    Item(item::UseItem),
    Morph(morph::Morph),
    Deform(Geometry, Box<crate::command::formula::Deformation>),
    Generate(generator::Generator),
    Smooth(smooth::Smoother),
    Snow(Geometry, bool),
    Splatter(i32),
    Extinguish,
    Gravity(i32),
    Cylinder(i32),
}

impl Shape {
    fn permission(&self) -> &'static str {
        match self {
            Self::Butcher(_) => "worldedit:brush.butcher",
            Self::Clipboard(_) => "worldedit:brush.clipboard",
            Self::Biome(..) => "worldedit:brush.biome",
            Self::Region(_, mode) => mode.permission(),
            Self::Splatter(_) => "worldedit:brush.splatter",
            Self::Snow(..) => "worldedit:brush.snow",
            Self::Smooth(brush) => brush.permission(),
            Self::Generate(generator) => generator.permission(),
            Self::Deform(_, brush) => brush.permission,
            Self::Heightmap(_) => "worldedit:brush.heightmap",
            Self::Item(item) => item.mode.permission(),
            Self::Morph(_) => "worldedit:brush.morph",
            Self::Sphere => "worldedit:brush.sphere",
            Self::Extinguish => "worldedit:brush.ex",
            Self::Gravity(_) => "worldedit:brush.gravity",
            Self::Cylinder(_) => "worldedit:brush.cylinder",
        }
    }
}

#[derive(Debug)]
pub(crate) struct Brush {
    shape: Shape,
    pattern: Pattern,
    radius: f64,
    hollow: bool,
    range: u32,
    mask: Option<Mask>,
    trace: Option<Mask>,
}

impl Brush {
    fn new(shape: Shape, pattern: Pattern, radius: f64, hollow: bool) -> Self {
        Self {
            shape,
            pattern,
            radius,
            hollow,
            range: 500,
            mask: None,
            trace: None,
        }
    }

    fn replace(&mut self, mut next: Self) {
        next.range = self.range;
        // forceBrush preserves the destination mask unless the new
        // command explicitly installs one, as /brush extinguish does.
        if next.mask.is_none() {
            next.mask = self.mask.take();
        }
        next.trace = self.trace.take();
        *self = next;
    }

    pub(super) fn act(&mut self, call: &mut Call) -> Result<bool> {
        if !call.source.has_permission(self.shape.permission())? {
            return Ok(false);
        }
        let mut origin = target_block::brush_target(call, self.range, self.trace.as_mut())?
            .ok_or_else(|| Error::message("No block in sight!"))?;
        call.prepare_tool(self.mask.as_mut())?;
        let radius = self.radius;
        let extent = (radius + 0.5).ceil().max(0.) as i32;
        let mut region = None;
        let height = match self.shape {
            Shape::Butcher(flags) => {
                crate::command::entities::brush(call, origin, radius, flags)?;
                return Ok(true);
            }
            Shape::Heightmap(ref mut map) => {
                map.apply(call, origin, radius, self.mask.as_mut())?;
                return Ok(true);
            }
            Shape::Item(ref item) => return item.click(call, origin, radius),
            Shape::Morph(brush) => {
                brush.apply(call, origin, radius, self.mask.as_mut())?;
                return Ok(true);
            }
            Shape::Smooth(ref mut brush) => {
                brush.apply(call, origin, radius, self.mask.as_mut())?;
                return Ok(true);
            }
            Shape::Snow(shape, stack) => {
                let mut bounds = shape.bounds(origin, radius)?;
                if shape == Geometry::Cylinder {
                    let height = (radius / 2.) as i32;
                    bounds.pos1.y = origin.y.saturating_sub(height);
                    bounds.pos2.y = origin.y.saturating_add(height);
                }
                crate::command::weather::snow::cover(
                    call,
                    bounds.bounded(call.pos),
                    stack,
                    self.mask.as_mut(),
                    |p| {
                        // ApplyLayer flattens ellipsoids to their bounding cuboid.
                        shape != Geometry::Cylinder || shape.contains(p - origin, radius)
                    },
                )?;
                return Ok(true);
            }
            Shape::Generate(ref generator) => {
                generator.apply(call, origin, radius, self.mask.as_mut())?;
                return Ok(true);
            }
            Shape::Deform(geometry, ref mut deform) => {
                let bounds = geometry.bounds(origin, radius)?;
                deform.apply(
                    call,
                    bounds,
                    || geometry.points(bounds, origin, radius),
                    self.mask.as_mut(),
                )?;
                return Ok(true);
            }
            Shape::Clipboard(ref mut stamp) => {
                stamp.paste(call, origin, self.mask.as_mut())?;
                return Ok(true);
            }
            Shape::Biome(geometry, column, ref target) => {
                operation::biome(
                    call,
                    geometry,
                    origin,
                    radius,
                    column,
                    target,
                    self.mask.as_mut(),
                )?;
                return Ok(true);
            }
            Shape::Splatter(_) => {
                region = Some(Region::prepare(
                    call,
                    Geometry::Sphere,
                    Mode::Set,
                    origin,
                    radius,
                )?);
                1
            }
            Shape::Region(geometry, mode) => {
                region = Some(Region::prepare(call, geometry, mode, origin, radius)?);
                1
            }
            Shape::Sphere | Shape::Extinguish => extent.saturating_mul(2).saturating_add(1),
            Shape::Gravity(height) => {
                gravity::run(call, origin, radius, height, &mut self.mask)?;
                return Ok(true);
            }
            Shape::Cylinder(height) => {
                generation::cylinder_height(&mut origin, height, call.pos.min_y, call.pos.max_y)
            }
        };
        generation::check_size(Point::new(extent, 0, extent), height)?;
        let mut splatter = if let Shape::Splatter(decay) = self.shape {
            Some((crate::function::Noise::new(), decay))
        } else {
            None
        };
        let cylinder = matches!(self.shape, Shape::Cylinder(_));
        let hollow = self.hollow;
        let read = self.mask.is_some() || call.state.mask.is_some();
        call.edit(|session| {
            let mut positions = Vec::new();
            let mut place = |offset| {
                let p = origin + offset;
                if !read {
                    return session.set_pattern(p, &mut self.pattern, None);
                }
                positions.push([p.x, p.y, p.z]);
                if positions.len() == BATCH {
                    self.paint(session, &positions)?;
                    positions.clear();
                }
                Ok(())
            };
            if let Some(region) = region {
                region.visit(|offset| {
                    if let Some((noise, decay)) = &mut splatter
                        && !splatter_accepts(offset, radius, *decay, noise.sample(1.))
                    {
                        return Ok(());
                    }
                    place(offset)
                })?;
            } else if cylinder {
                generation::make_cylinder([radius; 2], height, hollow, &mut place)?;
            } else {
                generation::make_sphere([radius; 3], hollow, &mut place)?;
            }
            self.paint(session, &positions)
        })?;
        Ok(true)
    }

    fn paint(&mut self, session: &mut EditSession, positions: &[[i32; 3]]) -> Result<()> {
        if positions.is_empty() {
            return Ok(());
        }
        let mut states = vec![-1; positions.len()];
        session
            .registry()
            .0
            .snapshot_points_into(positions, &mut states)?;
        for (&[x, y, z], raw) in positions.iter().zip(states) {
            let point = Point::new(x, y, z);
            let (source, blocks) = session.registry();
            let sample = self
                .pattern
                .sample_at(point, source, blocks, StateId::from_raw(raw))?;
            paint_state(sample, raw, |before, replacement| {
                session.queue_masked(
                    point,
                    replacement.state,
                    Some(before),
                    replacement.tag,
                    self.mask.as_mut(),
                )?;
                Ok(())
            })?;
        }
        Ok(())
    }
}

// SplatterMask compares one draw per region point before applying a
// pattern. At radius zero the ratio is NaN, so no voxel passes.
fn splatter_accepts(delta: Point, radius: f64, decay: i32, sample: f64) -> bool {
    let square = |n: i32| f64::from(n).powi(2);
    let distance = square(delta.x) + square(delta.y) + square(delta.z);
    splatter::accepts(distance, radius, f64::from(decay) / 10., sample)
}

/// EditSession evaluates the pattern before a destination mask rejects
/// the write. A skipped destination must still advance a random pattern.
fn paint_state(
    replacement: Sample<'_>,
    raw: i32,
    write: impl FnOnce(StateId, Sample<'_>) -> Result<()>,
) -> Result<()> {
    if let Some(before) = StateId::from_raw(raw) {
        write(before, replacement)?;
    }
    Ok(())
}

fn held(call: &mut Call) -> Result<String> {
    player(call)?;
    call.wands.prepare(call.source)?;
    Ok(call
        .source
        .held_item(Hand::Main)?
        .unwrap_or_else(|| "minecraft:air".to_owned()))
}

pub(in crate::command) fn unbind(call: &mut Call, args: &mut Arguments) -> Result<()> {
    args.finish()?;
    let key = held(call)?;
    let message = if call.wands.update(call.source, |wands| wands.unbind(&key))? {
        "Brush unbound from your current item."
    } else {
        "Your current item is not bound."
    };
    call.info(message)
}

fn limit(call: &mut Call, radius: f64) -> Result<()> {
    let maximum = call.wands.config().max_brush_radius;
    if crate::settings::exceeds(maximum, radius) {
        return Err(Error::BrushRadius(maximum));
    }
    Ok(())
}

fn install(tools: &mut super::Wands, key: String, brush: Brush) -> Result<Rc<RefCell<Brush>>> {
    tools.external.remove(&key);
    tools.active.remove(&key);
    tools.tools.remove(&key);
    if let Some(current) = tools.brushes.get(&key) {
        current
            .try_borrow_mut()
            .map_err(|_| Error::message("An operation is already in progress."))?
            .replace(brush);
        Ok(Rc::clone(current))
    } else {
        let next = Rc::new(RefCell::new(brush));
        tools.brushes.insert(key, Rc::clone(&next));
        Ok(next)
    }
}

pub(in crate::command) fn equip(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let key = held(call)?;
    let (shape, pattern, radius) = if call.literal == "heightmap" {
        let Some((map, radius)) = heightmap::Heightmap::parse(call, args, &key)? else {
            return Ok(());
        };
        (
            Shape::Heightmap(Box::new(map)),
            Pattern::Block(call.block("air")?),
            radius,
        )
    } else if call.literal == "butcher" {
        let radius = double(args.next().unwrap_or("5"), "[radius]", "any double")?;
        let flags = crate::command::entities::Categories::requested(args).permitted(call.source)?;
        (
            Shape::Butcher(flags),
            Pattern::Block(call.block("air")?),
            radius,
        )
    } else if matches!(call.literal, "morph" | "dilate" | "erode") {
        let radius = if call.literal == "morph"
            && args
                .peek()
                .is_some_and(|s| double(s, "[brushSize]", "any double").is_err())
        {
            5.
        } else {
            double(args.next().unwrap_or("5"), "[brushSize]", "any double")?
        };
        let brush = morph::Morph::parse(call.literal, args)?;
        (
            Shape::Morph(brush),
            Pattern::Block(call.block("air")?),
            radius,
        )
    } else if matches!(call.literal, "smooth" | "snowsmooth") {
        let (brush, radius) = smooth::Smoother::parse(call, args)?;
        (
            Shape::Smooth(brush),
            Pattern::Block(call.block("air")?),
            radius,
        )
    } else if matches!(call.literal, "deform" | "raise" | "lower") {
        let geometry = Geometry::parse(args.required("<shape>")?)?;
        let radius = if call.literal != "deform" {
            double(args.next().unwrap_or("5"), "[radius]", "any double")?
        } else if args.peek().is_some_and(|s| s.parse::<f64>().is_ok()) {
            double(args.required("[radius]")?, "[radius]", "any double")?
        } else {
            5.
        };
        let deform = crate::command::formula::Deformation::parse(call, args)?;
        (
            Shape::Deform(geometry, Box::new(deform)),
            Pattern::Block(call.block("air")?),
            radius,
        )
    } else if call.literal == "snow" {
        let geometry = Geometry::parse(args.required("<shape>")?)?;
        let radius = double(args.next().unwrap_or("5"), "[radius]", "any double")?;
        (
            Shape::Snow(geometry, args.flag('s')),
            Pattern::Block(call.block("air")?),
            radius,
        )
    } else if call.literal == "clipboard" {
        let stamp = stamp::Stamp::bind(call, args)?;
        (
            Shape::Clipboard(Box::new(stamp)),
            Pattern::Block(call.block("air")?),
            0.,
        )
    } else if call.literal == "biome" {
        let (geometry, radius) = operation::region(args)?;
        let keys = call.source.biomes()?;
        let name = args.required("<biomeType>")?;
        let target = crate::command::biomes::resolve_argument(&keys, name, "<biomeType>")?.clone();
        (
            Shape::Biome(geometry, args.flag('c'), target),
            Pattern::Block(call.block("air")?),
            radius,
        )
    } else if matches!(
        call.literal,
        "forest" | "feature" | "set" | "paint" | "apply"
    ) {
        let (geometry, radius) = operation::region(args)?;
        let mode = match call.literal {
            "forest" => Mode::Paint(generator::density(args, 20.)?),
            "feature" => Mode::Apply,
            _ => operation::mode(call.literal, args)?,
        };
        let action = if matches!(call.literal, "paint" | "apply") {
            args.required("<type>")?
        } else {
            call.literal
        };
        let (shape, pattern) = match action {
            "forest" | "feature" if action == "forest" || call.literal == "feature" => {
                // Paint and Apply take positional arguments before the
                // operation subcommand. Usage follows that selected child.
                args.usage = match call.literal {
                    "paint" => Some("<shape> [radius] [density] forest <type>"),
                    "apply" => Some("<shape> [radius] forest <type>"),
                    _ => None,
                };
                let generator = generator::Generator::parse(call, args, geometry, mode)?;
                (
                    Shape::Generate(generator),
                    Pattern::Block(call.block("air")?),
                )
            }
            "item" => (
                Shape::Item(item::UseItem::parse(call, args, geometry, mode)?),
                Pattern::Block(call.block("air")?),
            ),
            "set" => (Shape::Region(geometry, mode), call.pattern(args)?),
            _ => return Err(Error::InvalidSubcommand(action.to_owned())),
        };
        if let Mode::Paint(density) = mode
            && !(0.0..=100.0).contains(&density)
        {
            let detail = if density < 0. {
                "density must be >= 0"
            } else {
                "density must be <= 1"
            };
            return crate::command::feedback::illegal_argument(call.source, detail);
        }
        (shape, pattern, radius)
    } else if matches!(call.literal, "extinguish" | "gravity") {
        let radius = double(args.next().unwrap_or("5"), "[radius]", "any double")?;
        let shape = if call.literal == "gravity" {
            let height = match args.option('h') {
                None | Some("default-vertical-height") => call.wands.config().vertical_height,
                Some(raw) => crate::util::numbers::integer(raw).ok_or_else(|| {
                    Error::bad_value(
                        "[-h <height>]",
                        crate::command::arguments::number_error(raw),
                        "Any integer",
                    )
                })?,
            };
            Shape::Gravity(height)
        } else {
            Shape::Extinguish
        };
        (shape, Pattern::Block(call.block("air")?), radius)
    } else {
        let pattern = call.pattern(args)?;
        let radius = double(args.next().unwrap_or("2"), "[radius]", "any double")?;
        let shape = if call.literal == "splatter" {
            Shape::Splatter(args.integer("[decay]", 1)?)
        } else if call.literal == "cylinder" {
            Shape::Cylinder(args.integer("[height]", 1)?)
        } else {
            Shape::Sphere
        };
        (shape, pattern, radius)
    };
    args.finish()?;
    if matches!(shape, Shape::Butcher(_)) {
        let config = call.wands.config();
        let mut maximum = config.max_brush_radius;
        if call.source.has_permission("worldedit:butcher")? {
            maximum = maximum.max(config.butcher_max_radius);
        }
        if radius > f64::from(maximum) {
            use crate::command::feedback::ERROR;
            call.source.reply_styled(&[
                span("Maximum allowed brush radius: ", ERROR),
                span(&format!("{maximum}.0"), ERROR),
            ])?;
            return Ok(());
        }
    } else {
        limit(call, radius)?;
    }
    if let Shape::Splatter(decay) = shape
        && !(0..=10).contains(&decay)
    {
        use crate::command::feedback::ERROR;
        call.source.reply_styled(&[
            span("Splatter brush decay value: ", ERROR),
            span(&decay.to_string(), ERROR),
            span(" is out of range 0 - 10.", ERROR),
        ])?;
        return Ok(());
    }
    if let Shape::Cylinder(height) = shape {
        limit(call, height.into())?;
    }
    if call.source.blocks()?.id(&key).is_some() {
        let name = call
            .source
            .held_name(Hand::Main)?
            .unwrap_or_else(|| "Air".into());
        return Err(block_item_error(&name));
    }
    let mut brush = Brush::new(shape, pattern, radius, args.flag('h'));
    if matches!(brush.shape, Shape::Extinguish) {
        brush.mask = Some(call.mask("minecraft:fire", "[mask]")?);
    }
    let installed = call
        .wands
        .update(call.source, |wands| install(wands, key, brush))??;
    let brush = installed
        .try_borrow()
        .map_err(|_| Error::message("An operation is already in progress."))?;
    report(call, &brush.shape, radius)
}

fn report(call: &mut Call, shape: &Shape, radius: f64) -> Result<()> {
    match shape {
        Shape::Heightmap(_) => {
            use fabric::server::chat::RichSpan;
            unbind_hint(call)?;
            call.source.reply_rich(&[
                RichSpan::new("Heightmap brush equipped ("),
                RichSpan::new(&(radius as i32).to_string()),
                RichSpan::new(")."),
            ])?;
            return Ok(());
        }
        Shape::Item(item) => call.source.reply_styled(&[
            span("Set brush to ", PRIMARY),
            span(&item.description(), PRIMARY),
            span(".", PRIMARY),
        ])?,
        Shape::Butcher(_) => call.source.reply_styled(&[
            span("Butcher brush equipped (", PRIMARY),
            span(&(radius as i32).to_string(), PRIMARY),
            span(").", PRIMARY),
        ])?,
        Shape::Generate(generator) => call.source.reply_styled(&[
            span("Set brush to ", PRIMARY),
            span(&generator.description(), PRIMARY),
            span(".", PRIMARY),
        ])?,
        Shape::Deform(_, deform) => call.source.reply_styled(&[
            span("Set brush to ", PRIMARY),
            span(&format!("deformation of {}", deform.expression), PRIMARY),
            span(".", PRIMARY),
        ])?,
        Shape::Morph(_) => call.source.reply_styled(&[
            span("Morph brush shape equipped: ", PRIMARY),
            span(&(radius as i32).to_string(), PRIMARY),
            span(".", PRIMARY),
        ])?,
        Shape::Smooth(brush) => return brush.report(call, radius),
        Shape::Snow(_, stack) => call.source.reply_styled(&[
            span("Set brush to ", PRIMARY),
            span(
                if *stack {
                    "set snow stacker"
                } else {
                    "set snow"
                },
                PRIMARY,
            ),
            span(".", PRIMARY),
        ])?,
        Shape::Clipboard(_) => call.info("Clipboard brush shape equipped.")?,
        Shape::Biome(..) => {
            call.source.reply_styled(&[
                span("Set brush to ", PRIMARY),
                span("set set biome", PRIMARY),
                span(".", PRIMARY),
            ])?;
            // BrushCommands.biome sends this again after setOperationBasedBrush.
            unbind_hint(call)?;
        }
        Shape::Region(_, mode) => call.source.reply_styled(&[
            span("Set brush to ", PRIMARY),
            span(mode.description(), PRIMARY),
            span(".", PRIMARY),
        ])?,
        Shape::Gravity(_) => call.source.reply_styled(&[
            span("Gravity brush equipped (", PRIMARY),
            span(&(radius as i32).to_string(), PRIMARY),
            span(").", PRIMARY),
        ])?,
        Shape::Extinguish => call.source.reply_styled(&[
            span("Extinguisher equipped (", PRIMARY),
            span(&(radius as i32).to_string(), PRIMARY),
            span(").", PRIMARY),
        ])?,
        Shape::Splatter(decay) => call.source.reply_styled(&[
            span("Splatter brush shape equipped (", PRIMARY),
            span(&(radius as i32).to_string(), PRIMARY),
            span(" with ", PRIMARY),
            span(&decay.to_string(), PRIMARY),
            span(" decay).", PRIMARY),
        ])?,
        Shape::Sphere => call.source.reply_styled(&[
            span("Sphere brush shape equipped (", PRIMARY),
            span(&radius.round().to_string(), PRIMARY),
            span(").", PRIMARY),
        ])?,
        Shape::Cylinder(height) => call.source.reply_styled(&[
            span("Cylinder brush shape equipped (", PRIMARY),
            span(&(radius as i32).to_string(), PRIMARY),
            span(" by ", PRIMARY),
            span(&height.to_string(), PRIMARY),
            span(").", PRIMARY),
        ])?,
    }
    unbind_hint(call)
}

fn unbind_hint(call: &mut Call) -> Result<()> {
    call.source.reply_rich(&[
        rich("Run ", GRAY),
        rich("/brush unbind", LINK).click(Click::Suggest("/brush unbind")),
        rich(" while holding the item to unbind it.", GRAY),
    ])?;
    Ok(())
}

enum Change {
    Material(Pattern),
    Range(i32),
    Size(i32),
    Mask(Option<Mask>, bool),
}

fn range(value: i32) -> u32 {
    u32::try_from(value).unwrap_or(500).min(500)
}

pub(in crate::command) fn option(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let key = held(call)?;
    let change = match call.literal {
        "material" => Change::Material(call.pattern(args)?),
        "range" => Change::Range(integer(args.required("<range>")?, "<range>")?),
        "size" => Change::Size(integer(args.required("<size>")?, "<size>")?),
        _ => Change::Mask(
            args.next()
                .map(|name| call.mask_at(name, "[mask]"))
                .transpose()?,
            call.literal == "tracemask",
        ),
    };
    args.finish()?;
    if let Change::Size(value) = change {
        limit(call, value.into())?;
    }
    if let Some(tool) = call.wands.tools.get(&key).cloned()
        && let Ok(mut tool) = tool.try_borrow_mut()
        && let super::Tool::Distance(trace) | super::Tool::Build(trace, _) = &mut *tool
    {
        let result = match change {
            Change::Range(value) => {
                trace.range = (value >= 0).then(|| range(value));
                "Brush range set."
            }
            Change::Mask(mask, true) => {
                trace.mask = mask;
                if trace.mask.is_some() {
                    "Trace mask set."
                } else {
                    "Trace mask disabled."
                }
            }
            Change::Mask(Some(_), false) => "Brush mask set.",
            Change::Mask(None, false) => "Brush mask disabled.",
            Change::Material(_) => "Brush material set.",
            Change::Size(_) => "Brush size set.",
        };
        return call.info(result);
    }
    let brush = call.wands.brushes.get(&key).ok_or_else(|| {
        Error::message(
            "You have no brush bound to your current item. Try /brush sphere for a basic brush.",
        )
    })?;
    let mut brush = brush
        .try_borrow_mut()
        .map_err(|_| Error::message("An operation is already in progress."))?;
    let result = match change {
        Change::Material(pattern) => {
            brush.pattern = pattern;
            "Brush material set."
        }
        Change::Range(value) => {
            brush.range = range(value);
            "Brush range set."
        }
        Change::Size(value) => {
            brush.radius = value.into();
            "Brush size set."
        }
        Change::Mask(mask, true) => {
            brush.trace = mask;
            if brush.trace.is_some() {
                "Trace mask set."
            } else {
                "Trace mask disabled."
            }
        }
        Change::Mask(mask, false) => {
            brush.mask = mask;
            if brush.mask.is_some() {
                "Brush mask set."
            } else {
                "Brush mask disabled."
            }
        }
    };
    drop(brush);
    call.info(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reequipping_changes_material_and_shape_but_keeps_custom_range() {
        let material = |id| Pattern::Block(StateId::from_raw(id).unwrap());
        let mut brush = Brush::new(Shape::Sphere, material(3), 1., true);
        brush.range = 35;
        brush.replace(Brush::new(Shape::Cylinder(2), material(5), 2., false));
        assert_eq!(brush.range, 35);
        assert_eq!(brush.pattern.sample(Point::ZERO).state.raw(), 5);
        assert!(!brush.hollow);
        assert_eq!(brush.shape.permission(), "worldedit:brush.cylinder");
    }

    #[test]
    fn trace_range_caps_and_negative_values_reset_to_default() {
        assert_eq!([-1, 0, 2, 500, 501].map(range), [500, 0, 2, 500, 500]);
    }

    #[test]
    fn replacing_a_wand_and_removing_an_active_brush_preserve_outstanding_borrows() {
        use super::super::{Wand, Wands};
        let mut tools = Wands::default();
        let item = "minecraft:stick";
        let brush = || {
            Brush::new(
                Shape::Sphere,
                Pattern::Block(StateId::from_raw(1).unwrap()),
                1.,
                false,
            )
        };
        tools.external.insert(item.to_owned(), 5);
        install(&mut tools, item.to_owned(), brush()).unwrap();
        assert!(!tools.external.contains_key(item));
        tools.bind(item.to_owned(), Wand::Selection);
        install(&mut tools, item.to_owned(), brush()).unwrap();
        assert!(!tools.active.contains_key(item));
        assert!(tools.items().eq([item]));
        let shared = Rc::clone(&tools.brushes[item]);
        let active = shared.borrow_mut();
        assert!(install(&mut tools, item.to_owned(), brush()).is_err());
        assert!(tools.unbind(item));
        assert!(!tools.brushes.contains_key(item));
        assert!(!tools.unbind(item));
        assert!(tools.items().next().is_none());
        assert_eq!(active.radius, 1.);
        drop(active);
        install(&mut tools, item.to_owned(), brush()).unwrap();
        tools.bind(item.to_owned(), Wand::Navigation);
        assert_eq!(tools.active[item], Wand::Navigation);
        assert!(!tools.brushes.contains_key(item));
    }

    #[test]
    fn downward_brush_keeps_its_height_at_the_world_floor() {
        let mut origin = Point::new(42, -63, 17);
        assert_eq!(generation::cylinder_height(&mut origin, -6, -64, 319), 6);
        assert_eq!(origin, Point::new(42, -64, 17));
        assert_eq!(
            generation::cylinder_height(&mut origin, i32::MIN, -64, 319),
            0
        );
        origin.y = 318;
        assert_eq!(generation::cylinder_height(&mut origin, 6, -64, 319), 2);
    }

    #[test]
    fn splatter_uses_strict_squared_distance_threshold() {
        assert!(!splatter_accepts(Point::ZERO, 0., 1, 0.9));
        assert!(splatter_accepts(Point::ZERO, 2., 10, 0.1));
        assert!(!splatter_accepts(Point::EAST, 2., 10, 0.5));
        assert!(splatter_accepts(Point::EAST, 2., 10, 0.5001));
        assert!(splatter_accepts(Point::EAST * 2, 2., 0, 0.01));
        assert!(!splatter_accepts(Point::EAST * 2, 2., 5, 0.99));
    }
    #[test]
    fn rejected_destinations_still_consume_pattern_samples() {
        let pattern = || Pattern::Random {
            choices: (1..=32)
                .map(|id| {
                    (
                        f64::from(id) / 32.,
                        Pattern::Block(StateId::from_raw(id).unwrap()),
                    )
                })
                .collect(),
            noise: crate::function::Noise::seeded(37),
        };
        let (mut actual, mut reference) = (pattern(), pattern());
        for i in 0..128 {
            let expected = reference.sample(Point::ZERO);
            let raw = if i % 7 == 0 { -1 } else { 1 };
            let matches = i % 3 == 0;
            let mut observed = None;
            paint_state(actual.sample(Point::ZERO), raw, |_, sample| {
                if matches {
                    observed = Some(sample.state);
                }
                Ok(())
            })
            .unwrap();
            assert_eq!(observed, (matches && raw >= 0).then_some(expected.state));
        }
        assert_eq!(actual.sample(Point::ZERO), reference.sample(Point::ZERO));
    }
}
