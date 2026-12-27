// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! A reusable WorldEdit expression program. Parsing binds names to local
//! slots once, then evaluation reads only the compiled operation indices.
mod functions;
mod jvm;
mod lexer;
mod operators;
mod parser;
mod runtime;

use functions::Function;
use operators::{Binary, Unary};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Lexer,
    Parser,
    Evaluation,
    Timeout,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpressionError {
    pub kind: ErrorKind,
    pub position: i32,
    pub message: String,
}

impl ExpressionError {
    fn new(kind: ErrorKind, position: i32, message: impl Into<String>) -> Self {
        Self {
            kind,
            position,
            message: message.into(),
        }
    }
    fn evaluation(position: i32, message: impl std::fmt::Display) -> Self {
        let at = if position < 0 {
            String::new()
        } else {
            format!(" at {}", position + 1)
        };
        Self::new(
            ErrorKind::Evaluation,
            position,
            format!("Evaluation error{at}: {message}"),
        )
    }
}

impl std::fmt::Display for ExpressionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.message.fmt(f)
    }
}
impl std::error::Error for ExpressionError {}

type Result<T> = std::result::Result<T, ExpressionError>;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum QuerySpace {
    World,
    Absolute,
    Relative,
}

/// Resolve the block type and data pair for query(), queryAbs() or queryRel().
pub trait Environment {
    fn query(&self, space: QuerySpace, point: [f64; 3]) -> (i32, i32);
}

impl Environment for () {
    fn query(&self, _: QuerySpace, _: [f64; 3]) -> (i32, i32) {
        (0, 0)
    }
}

type Id = usize;

#[derive(Clone)]
enum Op {
    Value(f64),
    Variable(usize),
    InvalidAssignment {
        source: Id,
        error: Box<ExpressionError>,
    },
    Store(usize, Option<Binary>, Id),
    Increment {
        slot: usize,
        delta: f64,
        postfix: bool,
    },
    Unary(Unary, Id),
    Binary(Binary, Id, Id),
    Conditional(Id, Id, Id),
    Call(Function, Vec<Id>),
}

#[derive(Clone)]
struct Expr {
    at: i32,
    op: Op,
}

// WorldEdit reports loop and switch failures at the first token of
// the executing body, which may be on a new line after the condition.
struct Body<T> {
    at: i32,
    code: T,
}

enum Statement {
    Empty,
    Value(Id),
    Return(Id),
    Break,
    Continue,
    Group(Vec<Statement>),
    Branch {
        test: Id,
        yes: Box<Statement>,
        no: Option<Box<Statement>>,
    },
    Loop {
        init: Option<Id>,
        test: Id,
        update: Option<Id>,
        body: Body<Box<Statement>>,
        post_test: bool,
    },
    Range {
        slot: usize,
        first: Id,
        last: Id,
        body: Body<Box<Statement>>,
    },
    Switch {
        target: Id,
        cases: Vec<(f64, Body<Vec<Statement>>)>,
        default: Option<Body<Vec<Statement>>>,
    },
}

#[derive(Default)]
struct Locals {
    names: Vec<String>,
    ids: HashMap<String, usize>,
    values: Vec<Option<f64>>,
}

impl Locals {
    fn bind(&mut self, name: &str) -> usize {
        if let Some(&index) = self.ids.get(name) {
            return index;
        }
        let index = self.values.len();
        self.names.push(name.to_owned());
        self.ids.insert(name.to_owned(), index);
        self.values.push(None);
        index
    }

    fn read(&self, slot: usize, at: i32) -> Result<f64> {
        self.values[slot].ok_or_else(|| {
            ExpressionError::evaluation(
                at,
                format!("'{}' is not initialized yet", self.names[slot]),
            )
        })
    }

    fn set(&mut self, slot: usize, value: f64) -> f64 {
        self.values[slot] = Some(value);
        value
    }
}

fn constant(name: &str) -> Option<f64> {
    Some(match name {
        "e" => std::f64::consts::E,
        "pi" => std::f64::consts::PI,
        "true" => 1.,
        "false" => 0.,
        _ => return None,
    })
}

pub struct Expression {
    code: Vec<Expr>,
    statements: Vec<Statement>,
    slots: Locals,
    arguments: usize,
}

impl Expression {
    pub fn compile(input: &str, parameters: &[&str]) -> Result<Self> {
        let mut slots = Locals::default();
        for &name in parameters {
            if constant(name).is_some() || slots.ids.contains_key(name) {
                return Err(ExpressionError::evaluation(
                    -1,
                    format!("Tried to overwrite identifier '{name}'"),
                ));
            }
            let id = slots.bind(name);
            slots.set(id, 0.);
        }
        let (code, statements) = parser::parse(input, &mut slots)?;
        Ok(Self {
            code,
            statements,
            slots,
            arguments: parameters.len(),
        })
    }

    /// Fold pure literal arithmetic. Side effects and queries are never
    /// executed during optimization, even in short-circuit expressions.
    pub fn optimize(&mut self) {
        for i in 0..self.code.len() {
            let value = |index: Id| match self.code[index].op {
                Op::Value(n) => Some(n),
                _ => None,
            };
            let folded = match self.code[i].op {
                Op::Unary(op, v) => value(v).map(|x| op.apply(x)),
                Op::Binary(op, l, r) => value(l).zip(value(r)).map(|(a, b)| op.apply(a, b)),
                Op::Conditional(condition, yes, no) => {
                    value(condition).and_then(|n| value(if n != 0. { yes } else { no }))
                }
                _ => None,
            };
            if let Some(n) = folded {
                self.code[i].op = Op::Value(n)
            }
        }
    }

    pub fn slot_value(&self, name: &str) -> Option<f64> {
        constant(name).or_else(|| self.slots.values[*self.slots.ids.get(name)?])
    }

    pub fn evaluate(&mut self, values: &[f64], environment: &impl Environment) -> Result<f64> {
        self.evaluate_with_timeout(values, environment, 100)
    }

    /// The caller controls the time limit for each execution in milliseconds.
    pub fn evaluate_with_timeout(
        &mut self,
        values: &[f64],
        environment: &impl Environment,
        milliseconds: i32,
    ) -> Result<f64> {
        if values.len() > self.arguments {
            return Err(ExpressionError::evaluation(
                -1,
                "Too many expression variables",
            ));
        }
        for (slot, &value) in self.slots.values.iter_mut().zip(values) {
            *slot = Some(value);
        }
        let deadline = Instant::now() + Duration::from_millis(milliseconds.max(0) as u64);
        runtime::execute(
            &self.code,
            &self.statements,
            &mut self.slots,
            environment,
            deadline,
        )
    }
}

#[cfg(test)]
mod tests;
