// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Explicit control flow keeps loop exits scoped to the innermost
//! construct and propagates a return out of the entire expression.
use super::{Environment, ErrorKind, Expr, ExpressionError, Instant, Locals, Result, Statement};

mod value;

pub(super) trait Queries {
    fn lookup(
        &mut self,
        space: super::QuerySpace,
        point: [f64; 3],
        slots: &mut Locals,
    ) -> Result<(i32, i32)>;
}

impl<E: Environment> Queries for &E {
    fn lookup(
        &mut self,
        space: super::QuerySpace,
        point: [f64; 3],
        _: &mut Locals,
    ) -> Result<(i32, i32)> {
        Ok(self.query(space, point))
    }
}

enum Flow {
    Value(Option<f64>),
    Return(f64),
    Break,
    Continue,
}

struct Runtime<'a, E> {
    code: &'a [Expr],
    slots: &'a mut Locals,
    environment: E,
    deadline: Instant,
}

pub(super) fn execute(
    code: &[Expr],
    statements: &[Statement],
    slots: &mut Locals,
    environment: impl Queries,
    deadline: Instant,
) -> Result<f64> {
    let mut runtime = Runtime {
        code,
        slots,
        environment,
        deadline,
    };
    match runtime.run(statements)? {
        Flow::Return(n) | Flow::Value(Some(n)) => Ok(n),
        Flow::Value(None) => Err(ExpressionError::evaluation(
            -1,
            "Expression must result in a value",
        )),
        Flow::Break | Flow::Continue => Err(ExpressionError::evaluation(
            -1,
            "Cannot break or continue outside a loop",
        )),
    }
}

impl<E: Queries> Runtime<'_, E> {
    fn run(&mut self, statements: &[Statement]) -> Result<Flow> {
        let mut last = None;
        for statement in statements {
            match self.statement(statement)? {
                Flow::Value(value) => last = value,
                flow => return Ok(flow),
            }
        }
        Ok(Flow::Value(last))
    }

    fn statement(&mut self, statement: &Statement) -> Result<Flow> {
        match statement {
            Statement::Empty => Ok(Flow::Value(None)),
            Statement::Value(id) => Ok(Flow::Value(Some(self.value(*id)?))),
            Statement::Return(id) => Ok(Flow::Return(self.value(*id)?)),
            Statement::Break => Ok(Flow::Break),
            Statement::Continue => Ok(Flow::Continue),
            Statement::Group(list) => self.run(list),
            Statement::Branch { test, yes, no } => {
                if self.value(*test)? != 0. {
                    self.statement(yes)
                } else if let Some(other) = no {
                    self.statement(other)
                } else {
                    Ok(Flow::Value(None))
                }
            }
            Statement::Loop {
                init,
                test,
                update,
                body,
                post_test,
            } => {
                if let Some(init) = init {
                    self.value(*init)?;
                }
                let mut result = None;
                let mut iterations = 0;
                while (*post_test && iterations == 0) || self.value(*test)? != 0. {
                    self.check_iteration(iterations, body.at)?;
                    iterations += 1;
                    match self.statement(&body.code)? {
                        Flow::Break => break,
                        Flow::Continue => {}
                        Flow::Value(value) => result = value,
                        flow => return Ok(flow),
                    }
                    if let Some(update) = update {
                        self.value(*update)?;
                    }
                }
                Ok(Flow::Value(result))
            }
            Statement::Range {
                slot,
                first,
                last,
                body,
            } => {
                let mut counter = self.value(*first)?;
                let limit = self.value(*last)?;
                let mut result = None;
                let mut iterations = 0;
                while counter <= limit {
                    self.check_iteration(iterations, body.at)?;
                    iterations += 1;
                    self.slots.set(*slot, counter);
                    match self.statement(&body.code)? {
                        Flow::Break => break,
                        Flow::Continue => {}
                        Flow::Value(value) => result = value,
                        flow => return Ok(flow),
                    }
                    counter += 1.;
                }
                Ok(Flow::Value(result))
            }
            Statement::Switch {
                target,
                cases,
                default,
            } => {
                let value = self.value(*target)?;
                let mut last = None;
                let branches = cases
                    .iter()
                    .skip_while(|(key, _)| *key != value)
                    .map(|(_, branch)| branch)
                    .chain(default);
                for branch in branches {
                    match self.run(&branch.code)? {
                        Flow::Break => break,
                        Flow::Continue => {
                            return Err(ExpressionError::evaluation(
                                branch.at,
                                "Cannot continue in a switch",
                            ));
                        }
                        Flow::Value(value) => last = value,
                        flow => return Ok(flow),
                    }
                }
                Ok(Flow::Value(last))
            }
        }
    }

    fn check_iteration(&self, iterations: u32, body_at: i32) -> Result<()> {
        // ExpressionHelper checks before incrementing, starting from zero.
        if iterations > 256 {
            return Err(ExpressionError::evaluation(
                body_at,
                "Loop exceeded 256 iterations",
            ));
        }
        if Instant::now() > self.deadline {
            return Err(ExpressionError::new(
                ErrorKind::Timeout,
                -1,
                "Evaluation error: Calculations exceeded time limit.",
            ));
        }
        Ok(())
    }
}
