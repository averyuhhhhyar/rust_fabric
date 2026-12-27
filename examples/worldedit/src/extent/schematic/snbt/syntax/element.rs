// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Minecraft widens some array values and wraps heterogeneous lists. WorldEdit
//! requires a single element kind. Keep this check separate from NBT decoding.
use super::{Container, Invalid};
use crate::util::numbers;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kind {
    Byte,
    Short,
    Int,
    Long,
    Float,
    Double,
    String,
    Compound,
    List,
    ByteArray,
    IntArray,
    LongArray,
}

fn number(text: &str) -> Kind {
    use Kind::*;
    if text.eq_ignore_ascii_case("true") || text.eq_ignore_ascii_case("false") {
        return Byte;
    }
    let Some(suffix) = text.as_bytes().last() else {
        return String;
    };
    let body = text.get(..text.len() - 1).unwrap_or_default();
    match suffix.to_ascii_lowercase() {
        b'b' if numbers::integer(body).is_some_and(|n| i8::try_from(n).is_ok()) => Byte,
        b's' if numbers::integer(body).is_some_and(|n| i16::try_from(n).is_ok()) => Short,
        b'l' if numbers::long(body).is_some() => Long,
        b'f' if floating(body).is_some() => Float,
        b'd' if floating(body).is_some() => Double,
        _ if numbers::integer(text).is_some() => Int,
        _ if floating(text).is_some() => Double,
        _ => String,
    }
}

// Double.parseDouble also accepts binary exponents. Only the primitive
// token class and error display need this value. Item payloads are still
// decoded by Minecraft, never by this scanner.
fn floating(text: &str) -> Option<f64> {
    let abs = text.strip_prefix(['+', '-']).unwrap_or(text);
    if let Some(hex) = abs.strip_prefix("0x").or_else(|| abs.strip_prefix("0X")) {
        let (digits, exponent) = hex.split_once(['p', 'P'])?;
        let (left, right) = digits.split_once('.').unwrap_or((digits, ""));
        if left.is_empty() && right.is_empty() {
            return None;
        }
        let value = left
            .chars()
            .chain(right.chars())
            .try_fold(0.0, |n, c| Some(n * 16.0 + f64::from(c.to_digit(16)?)))?;
        let shift = exponent
            .parse::<i32>()
            .ok()?
            .saturating_sub(i32::try_from(right.len()).ok()?.saturating_mul(4));
        return Some(if text.starts_with('-') { -value } else { value } * 2.0f64.powi(shift));
    }
    if !matches!(abs, "Infinity" | "NaN")
        && !abs.ends_with(|c: char| c.is_ascii_digit() || c == '.')
    {
        return None;
    }
    text.parse().ok()
}

// Format only a rejected scalar. Keep normal array scans allocation free
// after the one shared token buffer has grown to the longest element.
fn describe(kind: Kind, text: &str) -> String {
    match kind {
        Kind::Byte if text.eq_ignore_ascii_case("true") => "1".into(),
        Kind::Byte if text.eq_ignore_ascii_case("false") => "0".into(),
        Kind::Int => numbers::integer(text).unwrap().to_string(),
        Kind::Byte | Kind::Short | Kind::Long => {
            numbers::long(&text[..text.len() - 1]).unwrap().to_string()
        }
        Kind::Float | Kind::Double => {
            let body = text.strip_suffix(['f', 'F', 'd', 'D']).unwrap_or(text);
            let n = floating(body).expect("classified floating token");
            if n.is_infinite() {
                return if n.is_sign_negative() {
                    "-Infinity"
                } else {
                    "Infinity"
                }
                .into();
            }
            let digits = if kind == Kind::Float {
                format!("{:?}", n as f32)
            } else {
                format!("{n:?}")
            };
            if n.is_finite() && n != 0.0 && !(0.001..1e7).contains(&n.abs()) {
                let exp = if kind == Kind::Float {
                    format!("{:E}", n as f32)
                } else {
                    format!("{n:E}")
                };
                if let Some((mantissa, power)) = exp.split_once('E')
                    && !mantissa.contains('.')
                {
                    return format!("{mantissa}.0E{power}");
                }
                exp
            } else {
                digits
            }
        }
        _ => text.to_owned(),
    }
}

impl Container {
    pub(super) fn scalar(
        &mut self,
        position: usize,
        text: &str,
        quoted: bool,
    ) -> Result<Option<String>, Invalid> {
        if *self == Self::Compound {
            return Ok(None);
        }
        let actual = if quoted && matches!(self, Self::List(_)) {
            Kind::String
        } else {
            number(text)
        };
        if let Self::Array(expected) = *self
            && actual != expected
        {
            let value = describe(actual, text);
            return Err(Invalid::Syntax {
                position: Some(position),
                message: format!("Expected {expected:?} token, got {actual:?}[value={value}]"),
            });
        }
        self.element(position, actual)?;
        if actual == Kind::String {
            // A leading numeric marker may select a number in the newer
            // Minecraft grammar even when WorldEdit reads plain text.
            if !quoted
                && text.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '+' | '-' | '.'))
            {
                return Ok(Some(format!("'{text}'")));
            }
            return Ok(None);
        }
        let suffix = match actual {
            Kind::Byte => "b",
            Kind::Short => "s",
            Kind::Int => "",
            Kind::Long => "L",
            _ => return Ok(None),
        };
        let digits = text.trim_start_matches(['+', '-']);
        let boolean = matches!(self, Self::Array(Kind::Byte))
            && (text.eq_ignore_ascii_case("true") || text.eq_ignore_ascii_case("false"));
        if quoted
            || !text.is_ascii()
            || boolean
            || (digits.starts_with('0') && digits.len() > 1 + suffix.len())
        {
            let mut value = describe(actual, text);
            value.push_str(suffix);
            return Ok(Some(value));
        }
        Ok(None)
    }

    pub(super) fn element(&mut self, position: usize, kind: Kind) -> Result<(), Invalid> {
        if let Self::List(first) = self {
            let expected = *first.get_or_insert(kind);
            if expected != kind {
                let structure = match expected {
                    Kind::Compound => Some("compound"),
                    Kind::List => Some("list"),
                    Kind::ByteArray => Some("byte array"),
                    Kind::IntArray => Some("int array"),
                    Kind::LongArray => Some("long array"),
                    _ => None,
                };
                if let Some(name) = structure {
                    return Err(Invalid::Syntax {
                        position: None,
                        message: format!("Expected {name} start"),
                    });
                }
                return Err(Invalid::Syntax {
                    position: Some(position),
                    message: format!("Expected {expected:?} list element, got {kind:?}"),
                });
            }
        }
        Ok(())
    }

    pub(super) fn as_element(self) -> Kind {
        match self {
            Container::Compound => Kind::Compound,
            Container::List(_) => Kind::List,
            Container::Array(Kind::Byte) => Kind::ByteArray,
            Container::Array(Kind::Int) => Kind::IntArray,
            Container::Array(Kind::Long) => Kind::LongArray,
            Container::Array(_) => unreachable!("only B, I and L introduce an array"),
        }
    }
}
