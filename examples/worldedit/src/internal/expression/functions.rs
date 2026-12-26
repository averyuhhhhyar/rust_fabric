// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
use super::{ExpressionError, QuerySpace, Result};

#[derive(Clone, Copy)]
pub(super) enum Function {
    Scalar(fn(f64) -> f64),
    Min,
    Max,
    Atan2,
    Query(QuerySpace),
    Swap,
    Rotate,
}

impl Function {
    pub fn resolve(name: &str, n: usize, at: i32) -> Result<Self> {
        let function = match name {
            "sin" => Self::Scalar(f64::sin),
            "cos" => Self::Scalar(f64::cos),
            "tan" => Self::Scalar(f64::tan),
            "asin" => Self::Scalar(f64::asin),
            "acos" => Self::Scalar(f64::acos),
            "atan" => Self::Scalar(f64::atan),
            "sinh" => Self::Scalar(f64::sinh),
            "cosh" => Self::Scalar(f64::cosh),
            "tanh" => Self::Scalar(f64::tanh),
            "sqrt" => Self::Scalar(f64::sqrt),
            "cbrt" => Self::Scalar(f64::cbrt),
            "abs" => Self::Scalar(f64::abs),
            "ceil" => Self::Scalar(f64::ceil),
            "floor" => Self::Scalar(f64::floor),
            "rint" => Self::Scalar(f64::round_ties_even),
            "exp" => Self::Scalar(f64::exp),
            "log" | "ln" => Self::Scalar(f64::ln),
            "log10" => Self::Scalar(f64::log10),
            "round" => Self::Scalar(java_round),
            "atan2" => Self::Atan2,
            "min" => Self::Min,
            "max" => Self::Max,
            "query" => Self::Query(QuerySpace::World),
            "queryAbs" => Self::Query(QuerySpace::Absolute),
            "queryRel" => Self::Query(QuerySpace::Relative),
            "rotate" => Self::Rotate,
            "swap" => Self::Swap,
            _ => {
                return Err(ExpressionError::evaluation(
                    at,
                    format!("Unknown function '{name}'"),
                ));
            }
        };
        let expected = match function {
            Self::Scalar(_) => 1,
            Self::Min | Self::Max => n.max(1),
            Self::Atan2 | Self::Swap => 2,
            Self::Rotate => 3,
            Self::Query(_) => 5,
        };
        if n != expected {
            return Err(ExpressionError::evaluation(
                at,
                format!(
                    "Incorrect number of arguments for function '{name}', expected {expected}, got {n}"
                ),
            ));
        }
        Ok(function)
    }
}

// Math.round rounds ties toward positive infinity and casts to a Java long.
fn java_round(x: f64) -> f64 {
    let floor = x.floor();
    let n = if x - floor >= 0.5 { floor + 1. } else { floor };
    n as i64 as f64
}
