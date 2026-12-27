// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Numeric operators follow the WorldEdit expression language, including
//! Java's narrowing casts and long shift distances.
#[derive(Debug, Clone, Copy)]
pub(super) enum Unary {
    Positive,
    Negate,
    Complement,
    Not,
    Factorial,
}

impl Unary {
    pub fn apply(self, value: f64) -> f64 {
        match self {
            Self::Positive => value,
            Self::Negate => -value,
            Self::Complement => !(value as i64) as f64,
            Self::Not => truth(value == 0.),
            Self::Factorial => match value as i32 {
                ..0 => 0.,
                171.. => f64::INFINITY,
                n => (2..=n).fold(1., |total, i| total * f64::from(i)),
            },
        }
    }
}

pub(super) fn truth(value: bool) -> f64 {
    if value { 1. } else { 0. }
}

fn ordered(value: f64) -> i64 {
    let bits = value.to_bits() as i64;
    if bits < 0 {
        i64::MIN.wrapping_sub(bits)
    } else {
        bits
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Binary {
    Or,
    And,
    Equal,
    Unequal,
    Near,
    Less,
    Greater,
    AtMost,
    AtLeast,
    LeftShift,
    RightShift,
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    Power,
}

impl Binary {
    /// The first two precedence levels are used by assignments and ternaries.
    pub fn parse(op: &str) -> Option<(Self, u8)> {
        use Binary::*;
        Some(match op {
            "||" => (Or, 3),
            "&&" => (And, 4),
            "==" => (Equal, 5),
            "!=" => (Unequal, 5),
            "~=" => (Near, 5),
            "<" => (Less, 6),
            ">" => (Greater, 6),
            "<=" => (AtMost, 6),
            ">=" => (AtLeast, 6),
            "<<" => (LeftShift, 7),
            ">>" => (RightShift, 7),
            "+" => (Add, 8),
            "-" => (Subtract, 8),
            "*" => (Multiply, 9),
            "/" => (Divide, 9),
            "%" => (Remainder, 9),
            "^" | "**" => (Power, 10),
            _ => return None,
        })
    }

    pub fn short_circuit(self, left: f64) -> Option<f64> {
        match self {
            Self::Or if left != 0. => Some(left),
            Self::And if left == 0. => Some(0.),
            _ => None,
        }
    }

    pub fn apply(self, a: f64, b: f64) -> f64 {
        match self {
            Self::And | Self::Or => self.short_circuit(a).unwrap_or(b),
            Self::Equal => truth(a == b),
            Self::Unequal => truth(a != b),
            Self::Near => truth(ordered(a).wrapping_sub(ordered(b)).wrapping_abs() <= 450_359_963),
            Self::Less => truth(a < b),
            Self::Greater => truth(a > b),
            Self::AtMost => truth(a <= b),
            Self::AtLeast => truth(a >= b),
            Self::LeftShift => (a as i64).wrapping_shl(b as i64 as u32) as f64,
            Self::RightShift => (a as i64).wrapping_shr(b as i64 as u32) as f64,
            Self::Add => a + b,
            Self::Subtract => a - b,
            Self::Multiply => a * b,
            Self::Divide => a / b,
            Self::Remainder => a % b,
            // Math.pow differs from the usual C pow for bases of absolute
            // value one and for an exponent of NaN with a base of one.
            Self::Power if b.is_nan() || (a.abs() == 1. && b.is_infinite()) => f64::NAN,
            Self::Power => a.powf(b),
        }
    }
}
