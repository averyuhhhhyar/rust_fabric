// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Expression-backed shapes. Compile once, then reuse the program's variable
//! slots for the entire visit, including out-of-region hull samples.
mod deform;
mod space;
pub(super) use deform::{Deformation, deform};

use super::{
    Arguments, Call, biomes, calculate,
    feedback::{PRIMARY, span},
    navigation,
};
use crate::{
    Error, Result,
    edit_session::EditSession,
    extent::clipboard::ClipboardView,
    function::{Pattern, split_state},
    history::BATCH,
    internal::expression::{Environment, ErrorKind, Expression, QuerySpace},
    math::BlockVector3 as Point,
    world::registry::{legacy_block, legacy_from_block},
};
use fabric::server::{biomes::Biome, blocks::StateId, commands::Context};
use space::{Coordinates, Shell};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
};

type Legacy = (i32, i32);
const UNMAPPED: Legacy = (-1, -1);

// Live IDs have meaning only under the current registry. Keep both caches
// local to this command and only resolve queried legacy states on demand.
#[derive(Default)]
struct Mappings {
    by_state: HashMap<StateId, Legacy>,
    by_key: HashMap<Legacy, Option<StateId>>,
}

impl Mappings {
    fn legacy(&mut self, source: &mut Context, state: StateId) -> Result<Legacy> {
        if let Some(&value) = self.by_state.get(&state) {
            return Ok(value);
        }
        let name = source.block_name(state)?;
        let (id, _) = split_state(&name);
        let value = legacy_from_block(id, |candidate| {
            source
                .block_state(candidate)
                .map(|found| found == Some(state))
        })?
        .unwrap_or(UNMAPPED);
        self.by_state.insert(state, value);
        Ok(value)
    }

    fn state(&mut self, source: &mut Context, key: Legacy) -> Result<Option<StateId>> {
        if let Some(&state) = self.by_key.get(&key) {
            return Ok(state);
        }
        let Some(name) = legacy_block(key.0, key.1) else {
            return Ok(None);
        };
        let state = source.block_state(name)?;
        self.by_key.insert(key, state);
        Ok(state)
    }
}

struct Queries<F> {
    coordinates: Coordinates,
    current: Point,
    read: RefCell<F>,
    failure: Cell<Option<Error>>,
}

impl<F: FnMut(Point) -> Result<Legacy>> Environment for Queries<F> {
    fn query(&self, space: QuerySpace, point: [f64; 3]) -> Legacy {
        let at = self.coordinates.query(space, self.current, point);
        match self.read.borrow_mut()(at) {
            Ok(value) => value,
            Err(error) => {
                self.failure.set(Some(error));
                UNMAPPED
            }
        }
    }
}

struct Formula {
    program: Expression,
    coordinates: Coordinates,
    timeout: i32,
    timed_out: usize,
    mappings: Mappings,
}

enum Input<'a> {
    Mask(Option<ClipboardView<'a>>),
    Block(StateId),
    Biome,
    Deform,
}

pub(crate) struct MaskExpression(Formula);

impl MaskExpression {
    pub(super) fn compile(call: &mut Call, input: &str, arg: &str) -> Result<Self> {
        let point = Point::ZERO;
        let bounds = crate::regions::CuboidRegion::new(point, point);
        let coordinates = Coordinates::new(bounds, point, true, false, false);
        let program = Expression::compile(input, &["x", "y", "z"])
            .map_err(|_| Error::bad_value(arg, "Invalid expression: {0}", "any mask"))?;
        Ok(Self(Formula {
            program,
            coordinates,
            timeout: calculate::timeout(call)?,
            timed_out: 0,
            mappings: Mappings::default(),
        }))
    }

    pub(super) fn refresh(&mut self, timeout: i32) {
        self.0.timeout = timeout;
        self.0.mappings = Mappings::default();
    }

    pub(super) fn test(
        &mut self,
        source: &mut Context,
        current: Point,
        extent: Option<ClipboardView<'_>>,
    ) -> Result<bool> {
        self.0.evaluate(source, current, Input::Mask(extent))
    }
}

impl Formula {
    fn compile(
        call: &mut Call,
        input: &str,
        coordinates: Coordinates,
        names: &[&str],
    ) -> Result<Self> {
        let program =
            Expression::compile(input, names).map_err(|err| Error::message(err.message))?;
        Ok(Self {
            program,
            coordinates,
            timeout: calculate::timeout(call)?,
            timed_out: 0,
            mappings: Mappings::default(),
        })
    }

    fn evaluate(&mut self, source: &mut Context, current: Point, input: Input<'_>) -> Result<bool> {
        let [x, y, z] = self.coordinates.input(current);
        let (id, data) = match input {
            Input::Block(state) => self.mappings.legacy(source, state)?,
            _ => UNMAPPED,
        };
        let inputs = [x, y, z, f64::from(id), f64::from(data)];
        let width = if matches!(input, Input::Block(_)) {
            5
        } else {
            3
        };
        let env = Queries {
            coordinates: self.coordinates,
            current,
            read: RefCell::new(|at: Point| {
                if let Input::Mask(Some(data)) = input {
                    return match data.block_at(at) {
                        Some(state) => self.mappings.legacy(source, state),
                        None => Ok((0, 0)),
                    };
                }
                let mut raw = [-1];
                source.snapshot_points_into(&[[at.x, at.y, at.z]], &mut raw)?;
                match StateId::from_raw(raw[0]) {
                    Some(state) => self.mappings.legacy(source, state),
                    None => Ok(UNMAPPED),
                }
            }),
            failure: Cell::new(None),
        };
        let outcome = self
            .program
            .evaluate_with_timeout(&inputs[..width], &env, self.timeout);
        if let Some(error) = env.failure.into_inner() {
            return Err(error);
        }
        match outcome {
            // ExpressionMask uses a positive comparison and treats evaluation
            // errors as a non-match. A failed world read still propagates above.
            Ok(value) if matches!(input, Input::Mask(_)) => Ok(value > 0.),
            Err(_) if matches!(input, Input::Mask(_)) => Ok(false),
            // The Java implementation rejects values <= 0, including -0.
            // NaN compares false there and must still select the point.
            Ok(value) => Ok(value > 0. || value.is_nan()),
            Err(error) if matches!(input, Input::Deform) => Err(Error::message(error.message)),
            Err(error) if error.kind == ErrorKind::Timeout => {
                self.timed_out += 1;
                Ok(false)
            }
            Err(_) if matches!(input, Input::Biome) => Ok(false),
            Err(error) => Err(Error::message(error.message)),
        }
    }

    fn block(
        &mut self,
        session: &mut EditSession,
        point: Point,
        default: StateId,
    ) -> Result<Option<StateId>> {
        let (source, _) = session.registry();
        if !self.evaluate(source, point, Input::Block(default))? {
            return Ok(None);
        }
        let before = self.mappings.legacy(source, default)?;
        let id = self
            .program
            .slot_value("type")
            .map_or(before.0, |n| n as i32);
        let data = self
            .program
            .slot_value("data")
            .map_or(before.1, |n| n as i32);
        let key = (id, data);
        if key == before {
            return Ok(Some(default));
        }
        Ok(self.mappings.state(source, key)?.or(Some(default)))
    }
}

fn material<T: Copy>(
    shell: &mut Option<Shell<T>>,
    point: Point,
    mut read: impl FnMut(Point) -> Result<Option<T>>,
) -> Result<Option<T>> {
    if let Some(shell) = shell {
        shell.material(point, read)
    } else {
        read(point)
    }
}

fn expression(args: &mut Arguments) -> Result<String> {
    let mut input = args.required("<expression...>")?.to_owned();
    while let Some(word) = args.next() {
        input.push(' ');
        input.push_str(word);
    }
    Ok(input)
}

enum Target {
    Blocks(Pattern),
    Biomes(Biome),
}

pub(super) fn generate(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let target = if call.literal == "/generate" {
        Target::Blocks(call.pattern(args)?)
    } else {
        let keys = call.source.biomes()?;
        Target::Biomes(biomes::resolve(&keys, args.required("<target>")?)?.clone())
    };
    let input = expression(args)?;
    let selection = call.selection()?;
    let bounds = selection.bounds;
    bounds.checked_len()?;
    let coordinates = Coordinates::new(
        bounds,
        call.origin()?,
        args.flag('r'),
        args.flag('o'),
        args.flag('c'),
    );
    let names: &[&str] = if matches!(target, Target::Biomes(_)) {
        &["x", "y", "z"]
    } else {
        &["x", "y", "z", "type", "data"]
    };
    let mut formula = Formula::compile(call, &input, coordinates, names)?;
    // Pattern samples and expression variables can depend on all earlier
    // evaluations, including shell neighbors outside the selection.
    let points = selection.points();
    let hollow = args.flag('h');
    let (affected, suffix) = match target {
        Target::Biomes(target) => {
            let mut shell = hollow.then(|| Shell::new(bounds)).transpose()?;
            let mut batch = Vec::new();
            let mut changed = 0;
            call.edit(|session| {
                for point in points {
                    let inside = material(&mut shell, point, |p| {
                        let (source, _) = session.registry();
                        Ok(formula.evaluate(source, p, Input::Biome)?.then_some(()))
                    })?;
                    if inside.is_some() {
                        // ArbitraryBiomeShape counts attempted writes even if
                        // the session mask later rejects a destination.
                        changed += 1;
                        batch.push((point, &target));
                        if batch.len() == BATCH {
                            session.paste_biomes(batch.drain(..))?;
                        }
                    }
                }
                session.paste_biomes(batch.into_iter())?;
                Ok(())
            })?;
            if formula.timed_out != 0 {
                return Err(Error::message(format!(
                    "Evaluation error: {changed} biomes changed. {} biomes took too long to evaluate (increase time with //timeout)",
                    formula.timed_out
                )));
            }
            (changed, " biomes affected.")
        }
        Target::Blocks(mut pattern) => {
            let mut shell = hollow.then(|| Shell::new(bounds)).transpose()?;
            // Hollow expressions can evaluate a neighbor before visiting it.
            // Cache only attached block entities, leaving the dense shell compact.
            let mut tags = HashMap::new();
            let position = navigation::free_position(call, Point::floor(call.pos))?;
            let changed = call.edit(|session| {
                for point in points {
                    if let Some(state) = material(&mut shell, point, |p| {
                        let (source, blocks) = session.registry();
                        let sample = pattern.sample_at(p, source, blocks, None)?;
                        let state = formula.block(session, p, sample.state)?;
                        if let Some(tag) = sample.tag
                            && state == Some(sample.state)
                            && bounds.index(p).is_some()
                        {
                            tags.insert(p, std::sync::Arc::clone(tag));
                        }
                        Ok(state)
                    })? {
                        session.set_full(point, state, None, tags.remove(&point).as_ref())?;
                    }
                }
                Ok(())
            })?;
            if formula.timed_out != 0 {
                return Err(Error::message(format!(
                    "Evaluation error: {changed} blocks changed. {} blocks took too long to evaluate (increase with //timeout).",
                    formula.timed_out
                )));
            }
            // GenerationCommands only tries to free the player after makeShape
            // returns successfully. Keep timeouts and failed edits in place.
            position.apply(call)?;
            (changed, " blocks have been created.")
        }
    };
    call.source
        .reply_styled(&[span(&affected.to_string(), PRIMARY), span(suffix, PRIMARY)])?;
    Ok(())
}
