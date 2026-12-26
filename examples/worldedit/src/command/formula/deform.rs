// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! RegionCommands.deform and EditSession.deformRegion. Evaluate the inverse
//! mapping and copy every full block before applying any destination writes.
use super::{
    Arguments, Call, Coordinates, Formula, Input, PURPLE, Point, QuerySpace, expression,
    navigation, span,
};
use crate::{Error, Result, command::clipboard, history::BATCH};
use fabric::server::{
    blocks::{StateId, Volume},
    commands::Context,
};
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

    fn read(&mut self, source: &mut Context, mut points: &[Point], air: StateId) -> Result<()> {
        while !points.is_empty() {
            let (row, rest) = points.split_at(run_length(points));
            let a = row[0];
            let b = row[row.len() - 1];
            let batch = source.snapshot_with_entities(Volume {
                min: a.min(b).into(),
                max: a.max(b).into(),
            })?;
            for i in 0..row.len() {
                let index = if a == b {
                    0
                } else if a > b {
                    row.len() - 1 - i
                } else {
                    i
                };
                self.push(
                    StateId::from_raw(batch.states[index]).unwrap_or(air),
                    batch.entities.get(index),
                );
            }
            points = rest;
        }
        Ok(())
    }
}

// Group contiguous forward, reverse and repeated samples. Never expand
// sparse reads into a bounding volume that could load unrelated chunks.
fn run_length(points: &[Point]) -> usize {
    let [a, b, ..] = points else {
        return points.len();
    };
    let step = *b - *a;
    if u64::from(step.x.unsigned_abs())
        + u64::from(step.y.unsigned_abs())
        + u64::from(step.z.unsigned_abs())
        > 1
    {
        return 1;
    }
    1 + points
        .windows(2)
        .take_while(|pair| pair[1] - pair[0] == step)
        .count()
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
    let air = call.block("air")?;
    let mut plan = Plan::default();
    let mut batch = Vec::new();
    let positions = || bounds.points().filter(|&p| selection.contains(p));
    for point in positions() {
        // The expression return value is ignored. Its variable assignments
        // determine the source coordinates, even for zero and negative values.
        formula.evaluate(call.source, point, Input::Deform)?;
        let sample = output(&formula, source)?;
        if let Some(data) = &clipboard {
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
            batch.push(sample);
            if batch.len() == BATCH {
                plan.read(call.source, &batch, air)?;
                batch.clear();
            }
        }
    }
    plan.read(call.source, &batch, air)?;
    let position = navigation::free_position(call, Point::floor(call.pos))?;
    let affected = call.edit(|session| {
        for (i, point) in positions().enumerate() {
            session.set_full(point, plan.states[i], None, plan.tags.get(&i))?;
        }
        Ok(())
    })?;
    position.apply(call)?;
    call.source.reply_styled(&[
        span(&affected.to_string(), PURPLE),
        span(" blocks have been deformed.", PURPLE),
    ])?;
    Ok(())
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

    #[test]
    fn runs_keep_repeated_reversed_and_sparse_samples_separate() {
        let p = Point::ZERO;
        let x = Point::EAST;
        let y = Point::UP;
        assert_eq!(run_length(&[p, p, p, x]), 3);
        assert_eq!(run_length(&[x, p, -x, p]), 3);
        assert_eq!(run_length(&[p, y, y + y]), 3);
        assert_eq!(run_length(&[p, x + y]), 1);
        assert_eq!(run_length(&[p, x + x]), 1);
        assert_eq!(
            run_length(&[p, Point::new(i32::MIN, i32::MIN, i32::MIN)]),
            1
        );
    }
}
