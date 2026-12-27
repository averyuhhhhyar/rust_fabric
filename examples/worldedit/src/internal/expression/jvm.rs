// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! A Java expression owns its named slot values. One parsed program can
//! stay warm on the calling thread. No object, handle, or JNI environment
//! survives a call. A nested evaluation checks out its own program.
use super::{ErrorKind, Expression, ExpressionError, Locals, QuerySpace, runtime};
use fabric::{
    FabricError, Result,
    java::{JDoubleArray, JObject, Java},
};
use std::{
    cell::Cell,
    collections::HashMap,
    time::{Duration, Instant},
};

#[fabric::java_method(class = "com.sk89q.worldedit.internal.expression.ExpressionBridge")]
fn query(
    java: &mut Java,
    environment: &JObject<'_>,
    space: i32,
    x: f64,
    y: f64,
    z: f64,
) -> Result<i64> {
}

#[fabric::java_method(class = "com.sk89q.worldedit.internal.expression.ExpressionBridge")]
fn fail(java: &mut Java, kind: i32, position: i32, message: &str) -> Result<()> {}

fn report<T>(java: &mut Java, error: ExpressionError) -> Result<T> {
    let kind = match error.kind {
        ErrorKind::Lexer => 0,
        ErrorKind::Parser => 1,
        ErrorKind::Evaluation => 2,
        ErrorKind::Timeout => 3,
    };
    // The JVM constructors attach the standard, one-based prefix.
    let message = error
        .message
        .split_once(": ")
        .map_or(error.message.as_str(), |(_, detail)| detail);
    fail(java, kind, error.position, message)?;
    Err(FabricError::WrongObjectType)
}

struct Program {
    source: String,
    parameters: String,
    expression: Expression,
    positions: Vec<usize>,
    inputs: Vec<f64>,
    buffer: Vec<f64>,
    optimized: bool,
}

thread_local! {
    static LAST: Cell<Option<Program>> = const { Cell::new(None) };
}

// A parameter can contain any separator. Each name has a decimal Unicode
// code point count followed by ':' and exactly that many code points.
fn names(mut encoded: &str) -> Result<Vec<&str>> {
    let mut result = Vec::new();
    while !encoded.is_empty() {
        let (length, tail) = encoded
            .split_once(':')
            .ok_or(FabricError::WrongObjectType)?;
        let count = length
            .parse::<usize>()
            .map_err(|_| FabricError::WrongObjectType)?;
        let mut chars = tail.chars();
        if count > 0 && chars.nth(count - 1).is_none() {
            return Err(FabricError::WrongObjectType);
        }
        encoded = chars.as_str();
        result.push(&tail[..tail.len() - encoded.len()]);
    }
    Ok(result)
}

impl Program {
    fn take(java: &mut Java, source: String, parameters: String) -> Result<Self> {
        if let Some(cached) = LAST.take()
            && cached.source == source
            && cached.parameters == parameters
        {
            return Ok(cached);
        }
        // Multiple arguments with the same name assign one slot, in order.
        let mut indices = HashMap::new();
        let mut variables = Vec::new();
        let mut positions = Vec::new();
        for name in names(&parameters)? {
            if super::constant(name).is_some() {
                fail(
                    java,
                    -1,
                    -1,
                    &format!("Tried to overwrite identifier '{name}'"),
                )?;
                return Err(FabricError::WrongObjectType);
            }
            let index = indices.entry(name).or_insert_with(|| {
                variables.push(name);
                variables.len() - 1
            });
            positions.push(*index);
        }
        let expression = match Expression::compile(&source, &variables) {
            Ok(expression) => expression,
            Err(error) => return report(java, error),
        };
        Ok(Self {
            source,
            parameters,
            buffer: vec![0.; expression.slots.values.len() * 2],
            inputs: vec![0.; positions.len()],
            expression,
            positions,
            optimized: false,
        })
    }

    fn put(mut self) {
        // Don't pin arbitrarily large source texts or input buffers on a
        // long-lived server thread. Slot state only belongs to the caller.
        if self.source.len() + self.parameters.len() <= 64 * 1024 {
            self.expression.slots.values.fill(None);
            LAST.set(Some(self));
        }
    }
}

// Two doubles per slot, value then presence. This preserves uninitialized
// variables separately from all possible values, including NaN and -0.0.
fn restore(slots: &mut Locals, buffer: &[f64]) {
    for (item, pair) in slots.values.iter_mut().zip(buffer.as_chunks::<2>().0) {
        *item = (pair[1] != 0.).then_some(pair[0]);
    }
}

struct Call<'a, 'env, 'local> {
    java: &'a mut Java<'env, 'local>,
    environment: JObject<'local>,
    storage: JDoubleArray<'local>,
    buffer: &'a mut [f64],
    failure: Option<FabricError>,
}

impl Call<'_, '_, '_> {
    fn publish(&mut self, slots: &Locals) -> Result<()> {
        for (&value, pair) in slots.values.iter().zip(self.buffer.as_chunks_mut::<2>().0) {
            pair[0] = value.unwrap_or(0.);
            pair[1] = if value.is_some() { 1. } else { 0. };
        }
        self.storage.set_region(self.java.env, 0, self.buffer)
    }

    fn read(
        &mut self,
        space: QuerySpace,
        [x, y, z]: [f64; 3],
        slots: &mut Locals,
    ) -> Result<(i32, i32)> {
        // A query can inspect the caller's variables or reenter evaluation.
        // Publish before calling out and refresh from the same owner after.
        self.publish(slots)?;
        let mode = match space {
            QuerySpace::World => 0,
            QuerySpace::Absolute => 1,
            QuerySpace::Relative => 2,
        };
        let pair = query(self.java, &self.environment, mode, x, y, z)?;
        self.storage.get_region(self.java.env, 0, self.buffer)?;
        restore(slots, self.buffer);
        Ok(((pair >> 32) as i32, pair as i32))
    }
}

impl runtime::Queries for &mut Call<'_, '_, '_> {
    fn lookup(
        &mut self,
        space: QuerySpace,
        point: [f64; 3],
        slots: &mut Locals,
    ) -> super::Result<(i32, i32)> {
        self.read(space, point, slots).map_err(|failure| {
            self.failure = Some(failure);
            ExpressionError::evaluation(-1, "Environment query failed")
        })
    }
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.Expressions")]
fn compile(java: &mut Java, source: String, parameters: String) -> Result<String> {
    let program = Program::take(java, source, parameters)?;
    // Only identifiers parsed from the ASCII grammar are joined here.
    let locals = program.expression.slots.names[program.expression.arguments..].join(",");
    program.put();
    Ok(locals)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.Expressions")]
#[allow(clippy::too_many_arguments)]
fn evaluate<'local>(
    java: &mut Java<'_, 'local>,
    source: String,
    parameters: String,
    storage: JObject<'local>,
    values: JObject<'local>,
    environment: JObject<'local>,
    timeout: i32,
    optimize: bool,
) -> Result<f64> {
    let mut program = Program::take(java, source, parameters)?;
    let storage = java.env.cast_local::<JDoubleArray>(storage)?;
    let values = java.env.cast_local::<JDoubleArray>(values)?;
    let len = values.len(java.env)?;
    if len > program.inputs.len() || storage.len(java.env)? != program.buffer.len() {
        return Err(FabricError::WrongObjectType);
    }
    storage.get_region(java.env, 0, &mut program.buffer)?;
    values.get_region(java.env, 0, &mut program.inputs[..len])?;
    let expression = &mut program.expression;
    restore(&mut expression.slots, &program.buffer);
    for (&index, &value) in program.positions.iter().zip(&program.inputs[..len]) {
        expression.slots.set(index, value);
    }
    if optimize && !program.optimized {
        expression.optimize();
        program.optimized = true;
    }
    let mut call = Call {
        java,
        environment,
        storage,
        buffer: &mut program.buffer,
        failure: None,
    };
    let deadline = Instant::now() + Duration::from_millis(timeout.max(0) as u64);
    let result = runtime::execute(
        &expression.code,
        &expression.statements,
        &mut expression.slots,
        &mut call,
        deadline,
    );
    if let Some(error) = call.failure {
        // Preserve a pending user exception without making another JNI call.
        return Err(error);
    }
    call.publish(&expression.slots)?;
    program.put();
    match result {
        Ok(value) => Ok(value),
        Err(error) => report(java, error),
    }
}
