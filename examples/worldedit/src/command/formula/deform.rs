// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! RegionCommands.deform and EditSession.deformRegion. Evaluate the inverse
//! mapping and copy every full block before applying any destination writes.
use super::{
    Arguments, Call, Coordinates, Formula, Input, PURPLE, Point, QuerySpace, expression,
    navigation, span,
};
use crate::{Error, Result, command::clipboard, history::BATCH};
use fabric::server::{blocks::StateId, commands::Context};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Default)]
struct Plan {
    states: Vec<StateId>,
    tags: BTreeMap<usize, Arc<[u8]>>,
}

impl Plan {
    fn push(&mut self, state: StateId, tag: Option<&Arc<[u8]>>) {
        if let Some(tag) = tag {
            self.tags.insert(self.states.len(), Arc::clone(tag));
        }
        self.states.push(state);
    }

    fn read(&mut self, source: &mut Context, points: &[[i32; 3]], air: StateId) -> Result<()> {
        let batch = source.snapshot_points_with_entities(points)?;
        for (row, raw) in batch.states.into_iter().enumerate() {
            self.push(
                StateId::from_raw(raw).unwrap_or(air),
                batch.entities.get(row),
            );
        }
        Ok(())
    }
}

fn output(formula: &Formula, transform: Coordinates) -> Result<Point> {
    let value = |name| {
        formula
            .program
            .slot_value(name)
            .ok_or_else(|| Error::message("Missing expression coordinate."))
    };
    let point = [value("x")?, value("y")?, value("z")?];
    Ok(transform.query(QuerySpace::World, Point::ZERO, point))
}

pub(in crate::command) fn deform(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let input = expression(args)?;
    let selection = call.selection()?;
    let bounds = selection.bounds;
    bounds.checked_len()?;
    let coordinates = |region, origin| {
        Coordinates::new(
            region,
            origin,
            args.flag('r'),
            args.flag('o'),
            args.flag('c'),
        )
    };
    let target = coordinates(bounds, call.origin()?);
    let clipboard = args
        .flag('l')
        .then(|| clipboard::holder(call))
        .transpose()?
        .map(|holder| holder.data);
    let source = clipboard.as_ref().map_or(target, |data| {
        let region = data.selection.bounds;
        coordinates(region, region.min())
    });
    let mut formula = Formula::compile(call, &input, target, &["x", "y", "z"])?;
    let positions = || bounds.points().filter(|&p| selection.contains(p));
    let plan = sample(
        call,
        &mut formula,
        source,
        positions(),
        clipboard.as_deref(),
    )?;
    let position = navigation::free_position(call, Point::floor(call.pos))?;
    let affected = plan.apply(call, positions(), None)?;
    position.apply(call)?;
    call.source.reply_styled(&[
        span(&affected.to_string(), PURPLE),
        span(" blocks have been deformed.", PURPLE),
    ])?;
    Ok(())
}

/// Read every source before applying the first write. Both command and
/// brush use the same sparse, tagged snapshot and expression coordinate rules.
fn sample(
    call: &mut Call,
    formula: &mut Formula,
    source: Coordinates,
    positions: impl Iterator<Item = Point>,
    clipboard: Option<&crate::extent::clipboard::BlockArrayClipboard>,
) -> Result<Plan> {
    let air = call.block("air")?;
    let mut plan = Plan::default();
    let mut batch = Vec::new();
    for point in positions {
        // The expression return value is ignored. Its variable assignments
        // determine the source coordinates, even for zero and negative values.
        formula.evaluate(call.source, point, Input::Deform)?;
        let sample = output(formula, source)?;
        if let Some(data) = clipboard {
            let index = data
                .selection
                .bounds
                .index(sample)
                .filter(|_| data.selection.contains(sample));
            if let Some(i) = index {
                plan.push(data.states[i], data.entities.get(&i));
            } else {
                plan.push(air, None);
            }
        } else {
            batch.push([sample.x, sample.y, sample.z]);
            if batch.len() == BATCH {
                plan.read(call.source, &batch, air)?;
                batch.clear();
            }
        }
    }
    plan.read(call.source, &batch, air)?;

    Ok(plan)
}

impl Plan {
    fn apply(
        &self,
        call: &mut Call,
        positions: impl Iterator<Item = Point>,
        mut mask: Option<&mut crate::function::Mask>,
    ) -> Result<usize> {
        call.edit(|session| {
            for (i, point) in positions.enumerate() {
                session.queue_masked(
                    point,
                    self.states[i],
                    None,
                    self.tags.get(&i),
                    mask.as_deref_mut(),
                )?;
            }
            Ok(())
        })
    }
}

/// Deform's program and optional placement origin belong to the bound
/// brush. Its selection and timeout are read again at each click.
pub(in crate::command) struct Deformation {
    pub(in crate::command) expression: String,
    formula: Formula,
    offset: Option<Point>,
    pub(in crate::command) permission: &'static str,
}

impl std::fmt::Debug for Deformation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Deformation")
            .field("offset", &self.offset)
            .finish_non_exhaustive()
    }
}
impl Deformation {
    pub(in crate::command) fn parse(call: &mut Call, args: &mut Arguments) -> Result<Self> {
        let (permission, expression) = match call.literal {
            "raise" => ("worldedit:brush.raise", "y-=1"),
            "lower" => ("worldedit:brush.lower", "y+=1"),
            _ => ("worldedit:brush.deform", args.next().unwrap_or("y-=0.2")),
        };
        let expression = expression.to_owned();
        let initial = crate::regions::CuboidRegion::new(Point::ZERO, Point::ZERO);
        let mut formula = Formula::compile(
            call,
            &expression,
            Coordinates::new(initial, Point::ZERO, true, false, false),
            &["x", "y", "z"],
        )?;
        formula.program.optimize();
        let offset = if call.literal != "deform" || args.flag('r') {
            Some(Point::ZERO)
        } else if args.flag('o') {
            Some(call.origin()?)
        } else {
            None
        };
        Ok(Self {
            permission,
            expression,
            formula,
            offset,
        })
    }

    pub(in crate::command) fn apply(
        &mut self,
        call: &mut Call,
        bounds: crate::regions::CuboidRegion,
        contains: impl Fn(Point) -> bool,
        mask: Option<&mut crate::function::Mask>,
    ) -> Result<()> {
        bounds.checked_len()?;
        let transform = Coordinates::new(
            bounds,
            self.offset.unwrap_or_default(),
            false,
            self.offset.is_some(),
            false,
        );
        self.formula.coordinates = transform;
        self.formula.timeout = super::calculate::timeout(call)?;
        self.formula.mappings = super::Mappings::default();
        let positions = || bounds.points().filter(|&point| contains(point));
        let plan = sample(call, &mut self.formula, transform, positions(), None)?;
        plan.apply(call, positions(), mask)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assigned_coordinates_use_the_source_transform_even_for_negative_results() {
        use crate::{internal::expression::Expression, regions::CuboidRegion};
        let region = CuboidRegion::new(Point::new(4, 10, 6), Point::new(5, 10, 6));
        let target = Coordinates::new(region, region.min(), false, false, false);
        let copied = region.translate(Point::new(-11, 3, 2));
        let source = Coordinates::new(copied, copied.min(), false, false, false);
        let mut formula = Formula {
            program: Expression::compile("x=-x", &["x", "y", "z"]).unwrap(),
            coordinates: target,
            timeout: 100,
            timed_out: 0,
            mappings: Default::default(),
        };
        assert_eq!(
            formula
                .program
                .evaluate(&target.input(region.max()), &())
                .unwrap(),
            -1.
        );
        assert_eq!(output(&formula, source).unwrap(), copied.min());
        assert_eq!(
            formula
                .program
                .evaluate(&target.input(region.min()), &())
                .unwrap(),
            1.
        );
        assert_eq!(output(&formula, source).unwrap(), copied.max());
    }
}
