// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Display blocks and items in WorldEdit's compact syntax. Traverse the
//! ordered stream so the order of keys survives in both chat and copy text.
pub(crate) mod syntax;

use super::nbt;
use crate::{Error, Result};
use fabric::java::{JByteArray, JObject, JString, Java, string_from_utf16};
use fastnbt::stream::{Parser, Value};
use std::fmt::{self, Write};

fn string(out: &mut String, text: &str) {
    if text
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
    {
        out.push_str(text);
        return;
    }
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    out.push(quote);
    for c in text.chars() {
        if c == quote || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push(quote);
}

fn array(out: &mut String, kind: char, values: &[impl fmt::Display]) {
    write!(out, "[{kind};").unwrap();
    for (i, x) in values.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        write!(out, "{x}").unwrap();
        if kind != 'I' {
            out.push(kind);
        }
    }
    out.push(']');
}

#[derive(Clone, Copy)]
pub(crate) enum Decimal {
    Float(f32),
    Double(f64),
}

#[fabric::java_method(class = "java.lang.Float", name = "toString")]
fn float(java: &mut Java, value: f32) -> fabric::Result<String> {}

#[fabric::java_method(class = "java.lang.Double", name = "toString")]
fn double(java: &mut Java, value: f64) -> fabric::Result<String> {}

impl Decimal {
    pub(crate) fn format(self, java: &mut Java) -> fabric::Result<String> {
        match self {
            Self::Float(v) => float(java, v),
            Self::Double(v) => double(java, v),
        }
    }
}

/// A borrowed root needs no changes. Send a replacement compound only when
/// Minecraft needs a different spelling. Diagnostics never start with a brace.
/// Valid, unchanged block literals skip this call after the UTF-16 span scan.
#[fabric::java_export(class = "dev.rustfabric.worldedit.NbtText")]
fn diagnostic<'a>(java: &mut Java<'_, 'a>, text: String) -> fabric::Result<JString<'a>> {
    match syntax::parse_tag(&text) {
        Ok(std::borrow::Cow::Borrowed(_)) => java.env.new_string(""),
        Ok(std::borrow::Cow::Owned(tag)) => java.env.new_string(tag),
        Err(error) => match error.unpaired_message(&text) {
            Some(units) => string_from_utf16(java.env, &units),
            None => java.env.new_string(error.message(&text)),
        },
    }
}

/// Share the command formatter with the JVM block and item views. Validate the
/// size before copying a caller-provided array, then check the complete stream.
#[fabric::java_export(class = "dev.rustfabric.worldedit.NbtText")]
fn display<'a>(java: &mut Java<'_, 'a>, input: JObject<'a>) -> fabric::Result<String> {
    let array = java.env.cast_local::<JByteArray>(input)?;
    if array.len(java.env)? > nbt::BYTES {
        return Err(fabric::FabricError::ParseFailed(
            "oversized NBT root".into(),
        ));
    }
    let data = java.env.convert_byte_array(&array)?;
    let mut output = String::new();
    append(&mut output, &data, |number| number.format(java)).map_err(|failure| match failure {
        Error::Game(error) => error,
        _ => fabric::FabricError::ParseFailed("invalid NBT root".into()),
    })?;
    Ok(output)
}

fn decimal(
    out: &mut String,
    value: Decimal,
    format: &mut impl FnMut(Decimal) -> fabric::Result<String>,
) -> Result<()> {
    let x = match value {
        Decimal::Float(v) => f64::from(v),
        Decimal::Double(v) => v,
    };
    // Java prints small integers with a decimal point and one digit.
    // Outside this exact subset, use the JVM's shortest representation,
    // including its rounding of ties and single-digit subnormals.
    if x.fract() == 0. && x.abs() < 1e7 {
        write!(out, "{x:.1}").unwrap();
    } else {
        out.push_str(&format(value)?);
    }
    Ok(())
}

fn invalid() -> Error {
    Error::message("Invalid block entity data.")
}

fn children(
    out: &mut String,
    parser: &mut Parser<&[u8]>,
    format: &mut impl FnMut(Decimal) -> fabric::Result<String>,
) -> Result<()> {
    let mut first = true;
    loop {
        let next = parser.next().map_err(|_| invalid())?;
        let name = match &next {
            Value::ListEnd | Value::CompoundEnd => return Ok(()),
            Value::Compound(k)
            | Value::List(k, ..)
            | Value::String(k, ..)
            | Value::Byte(k, ..)
            | Value::Int(k, ..)
            | Value::Long(k, ..)
            | Value::Short(k, ..)
            | Value::Float(k, ..)
            | Value::Double(k, ..)
            | Value::ByteArray(k, ..)
            | Value::IntArray(k, ..)
            | Value::LongArray(k, ..) => k,
        };
        if !first {
            out.push(',');
        }
        first = false;
        if let Some(key) = name {
            string(out, key);
            out.push(':');
        }
        match next {
            Value::Compound(_) | Value::List(..) => {
                let (open, close) = if matches!(next, Value::Compound(_)) {
                    ('{', '}')
                } else {
                    ('[', ']')
                };
                out.push(open);
                children(out, parser, format)?;
                out.push(close);
            }
            Value::Byte(_, x) => write!(out, "{x}B").unwrap(),
            Value::Short(_, x) => write!(out, "{x}S").unwrap(),
            Value::Int(_, x) => write!(out, "{x}").unwrap(),
            Value::Long(_, x) => write!(out, "{x}L").unwrap(),
            Value::Float(_, x) => {
                decimal(out, Decimal::Float(x), format)?;
                out.push('F');
            }
            Value::Double(_, x) => {
                decimal(out, Decimal::Double(x), format)?;
                out.push('D');
            }
            Value::ByteArray(_, v) => array(out, 'B', &v),
            Value::IntArray(_, v) => array(out, 'I', &v),
            Value::LongArray(_, v) => array(out, 'L', &v),
            Value::String(_, v) => string(out, &v),
            Value::ListEnd | Value::CompoundEnd => unreachable!(),
        }
    }
}

pub(crate) fn append(
    out: &mut String,
    data: &[u8],
    mut format: impl FnMut(Decimal) -> fabric::Result<String>,
) -> Result<()> {
    // Includes the nesting and array length limits used for schematics.
    nbt::validate(data).map_err(|_| invalid())?;
    let mut parser = Parser::new(data);
    if !matches!(parser.next(), Ok(Value::Compound(_))) {
        return Err(invalid());
    }
    out.push('{');
    children(out, &mut parser, &mut format)?;
    out.push('}');
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fastnbt::{ByteArray, IntArray, LongArray};
    use serde::Serialize;

    #[test]
    fn empty_tokens_quotes_and_subnormal_suffixes() {
        let mut values = std::collections::BTreeMap::new();
        values.insert("", "b");
        values.insert("c", "quote' and \" both");
        values.insert("e", "");
        assert_eq!(render(values), r#"{:b,c:'quote\' and " both',e:}"#);
        #[derive(Serialize)]
        struct Corners {
            a: f32,
            b: f64,
            c: f64,
        }
        let bytes = fastnbt::to_bytes(&Corners {
            a: f32::from_bits(1),
            b: f64::from_bits(1),
            c: -0.0,
        })
        .unwrap();
        let mut out = String::new();
        append(&mut out, &bytes, |number| {
            Ok(match number {
                Decimal::Float(v) if v.to_bits() == 1 => "1.4E-45",
                Decimal::Double(v) if v.to_bits() == 1 => "4.9E-324",
                _ => unreachable!(),
            }
            .to_string())
        })
        .unwrap();
        assert_eq!(out, "{a:1.4E-45F,b:4.9E-324D,c:-0.0D}");
    }
    fn render(data: impl Serialize) -> String {
        let mut out = String::new();
        append(
            &mut out,
            &fastnbt::to_bytes(&data).unwrap(),
            |_| unreachable!(),
        )
        .unwrap();
        out
    }

    #[test]
    fn stock_chest_key_order_and_quoted_values() {
        #[derive(Serialize)]
        struct Chest<'a> {
            #[serde(rename = "Items")]
            items: Vec<Item<'a>>,
            #[serde(rename = "CustomName")]
            name: &'a str,
            id: &'a str,
        }
        #[derive(Serialize)]
        struct Item<'a> {
            #[serde(rename = "Slot")]
            slot: i8,
            id: &'a str,
            count: i32,
        }
        let chest = Chest {
            items: vec![Item {
                slot: 0,
                id: "minecraft:gold_ingot",
                count: 3,
            }],
            name: "Survey chest",
            id: "minecraft:chest",
        };
        assert_eq!(
            render(chest),
            "{Items:[{Slot:0B,id:'minecraft:gold_ingot',count:3}],CustomName:'Survey chest',id:'minecraft:chest'}"
        );
    }

    #[test]
    fn typed_arrays_numbers_and_escaped_keys() {
        #[derive(Serialize)]
        struct Numbers {
            a: i8,
            b: i16,
            c: i32,
            d: i64,
            e: f32,
            f: f64,
            h: ByteArray,
            i: IntArray,
            j: LongArray,
        }
        let n = Numbers {
            a: 1,
            b: 2,
            c: 3,
            d: 4,
            e: 5.,
            f: 6.,
            h: ByteArray::new(vec![1, -3]),
            i: IntArray::new(vec![1, -2]),
            j: LongArray::new(vec![42]),
        };
        assert_eq!(
            render(n),
            "{a:1B,b:2S,c:3,d:4L,e:5.0F,f:6.0D,h:[B;1B,-3B],i:[I;1,-2],j:[L;42L]}"
        );
        let list = std::collections::BTreeMap::from([(
            "my:tag",
            vec!["o'neil", "two\"more", "one\\two", "☃🚀"],
        )]);
        assert_eq!(
            render(list),
            r#"{'my:tag':["o'neil",'two"more','one\\two','☃🚀']}"#
        );
        assert!(
            append(
                &mut String::new(),
                &[10, 0, 0, 7, 0, 0, 127, 255, 255, 255],
                |_| unreachable!()
            )
            .is_err()
        );
    }
}
