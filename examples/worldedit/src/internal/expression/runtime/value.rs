// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
use super::super::{Binary, Expr, ExpressionError, Function, Id, Op, Result, operators::truth};
use super::{Queries, Runtime};

impl<E: Queries> Runtime<'_, E> {
    pub(super) fn value(&mut self, id: Id) -> Result<f64> {
        self.eval(id, 0)
    }

    fn eval(&mut self, id: Id, depth: u8) -> Result<f64> {
        let Expr { op, at } = &self.code[id];
        if depth >= 96 {
            return Err(ExpressionError::evaluation(
                *at,
                "Expression nested too deeply",
            ));
        }
        let next = depth + 1;
        match *op {
            Op::Value(value) => Ok(value),
            Op::InvalidAssignment { source, ref error } => {
                self.eval(source, next)?;
                Err((**error).clone())
            }
            Op::Variable(slot) => self.slots.read(slot, *at),
            Op::Store(slot, op, expr) => {
                let mut value = self.eval(expr, next)?;
                if let Some(binary) = op {
                    value = binary.apply(self.slots.read(slot, *at)?, value);
                }
                Ok(self.slots.set(slot, value))
            }
            Op::Increment {
                slot,
                delta,
                postfix,
            } => {
                let value = self.slots.read(slot, *at)?;
                self.slots.set(slot, value + delta);
                Ok(if postfix { value } else { value + delta })
            }
            Op::Unary(op, id) => Ok(op.apply(self.eval(id, next)?)),
            Op::Binary(_, _, _) if depth >= 24 => self.chain(id, next),
            Op::Binary(op, l, r) => {
                let left = self.eval(l, next)?;
                self.combine(op, left, r, next)
            }
            Op::Conditional(test, yes, no) => {
                let condition = self.eval(test, next)?;
                self.eval(if condition != 0. { yes } else { no }, next)
            }
            Op::Call(function, ref args) => self.call(function, args, next),
        }
    }

    fn combine(&mut self, operator: Binary, left: f64, right: Id, depth: u8) -> Result<f64> {
        if let Some(value) = operator.short_circuit(left) {
            return Ok(value);
        }
        Ok(operator.apply(left, self.eval(right, depth)?))
    }

    /// The parser builds left-associative chains iteratively. Keep small
    /// expressions on the stack, then collect outstanding operations in
    /// reverse so even a very long sum evaluates left to right.
    fn chain(&mut self, mut id: Id, depth: u8) -> Result<f64> {
        let mut pending = Vec::new();
        while let Op::Binary(op, left, right) = self.code[id].op {
            pending.push((op, right));
            id = left;
        }
        let mut value = self.eval(id, depth)?;
        for (op, right) in pending.into_iter().rev() {
            value = self.combine(op, value, right, depth)?;
        }
        Ok(value)
    }

    fn variable(&self, id: Id) -> Option<usize> {
        if let Op::Variable(slot) = self.code[id].op {
            Some(slot)
        } else {
            None
        }
    }

    fn call(&mut self, function: Function, args: &[Id], depth: u8) -> Result<f64> {
        match function {
            Function::Scalar(f) => Ok(f(self.eval(args[0], depth)?)),
            Function::Atan2 => Ok(self.eval(args[0], depth)?.atan2(self.eval(args[1], depth)?)),
            Function::Min | Function::Max => {
                let minimum = matches!(function, Function::Min);
                let mut value = self.eval(args[0], depth)?;
                for &id in &args[1..] {
                    let other = self.eval(id, depth)?;
                    // Guava Doubles delegates pairwise comparisons to Math.
                    // NaN propagates and signed zeros are ordered -0 < +0.
                    // Evaluate every argument even after seeing the first NaN.
                    if !value.is_nan()
                        && (other.is_nan()
                            || if minimum {
                                other.total_cmp(&value).is_lt()
                            } else {
                                other.total_cmp(&value).is_gt()
                            })
                    {
                        value = other;
                    }
                }
                Ok(value)
            }
            Function::Swap | Function::Rotate => {
                let a = self.variable(args[0]).expect("parser checked variable");
                let b = self.variable(args[1]).expect("parser checked variable");
                let angle = if matches!(function, Function::Rotate) {
                    Some(self.eval(args[2], depth)?)
                } else {
                    None
                };
                let x = self.slots.read(a, self.code[args[0]].at)?;
                let y = self.slots.read(b, self.code[args[1]].at)?;
                let (x, y) = match angle {
                    Some(radians) => {
                        let (sin, cos) = radians.sin_cos();
                        (x * cos - y * sin, x * sin + y * cos)
                    }
                    None => (y, x),
                };
                self.slots.set(a, x);
                self.slots.set(b, y);
                Ok(0.)
            }
            Function::Query(space) => {
                let point = [
                    self.eval(args[0], depth)?,
                    self.eval(args[1], depth)?,
                    self.eval(args[2], depth)?,
                ];
                let kind = self.eval(args[3], depth)?;
                let data = self.eval(args[4], depth)?;
                let (actual_kind, actual_data) =
                    self.environment.lookup(space, point, self.slots)?;
                // Query parameters that name a slot refer to its current
                // value, including changes made by a later argument or
                // a reentrant environment lookup. Evaluate other inputs once.
                let kind_slot = self.variable(args[3]);
                let data_slot = self.variable(args[4]);
                let current = |slot: Option<usize>, value| {
                    slot.and_then(|i| self.slots.values[i]).unwrap_or(value)
                };
                let kind = current(kind_slot, kind);
                let data = current(data_slot, data);
                let actual_kind = f64::from(actual_kind);
                let actual_data = f64::from(actual_data);
                let matched =
                    (kind == -1. || kind == actual_kind) && (data == -1. || data == actual_data);
                if let Some(slot) = kind_slot {
                    self.slots.set(slot, actual_kind);
                }
                if let Some(slot) = data_slot {
                    self.slots.set(slot, actual_data);
                }
                Ok(truth(matched))
            }
        }
    }
}
