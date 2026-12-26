// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! WorldEdit uses LinStringIO when displaying a BaseBlock. Traverse the
//! original stream so the order of keys survives in both chat and copy text.
use super::nbt;
use crate::{Error, Result};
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

fn decimal(out: &mut String, value: impl fmt::Display + fmt::UpperExp, n: f64) {
    if n.is_infinite() {
        out.push_str(if n < 0. { "-Infinity" } else { "Infinity" });
    } else if n != 0. && n.is_finite() && !(0.001..1e7).contains(&n.abs()) {
        let text = format!("{value:E}");
        let (mantissa, exponent) = text.split_once('E').unwrap();
        out.push_str(mantissa);
        if !mantissa.contains('.') {
            out.push_str(".0");
        }
        out.push('E');
        out.push_str(exponent);
    } else {
        write!(out, "{value}").unwrap();
        if n.fract() == 0. {
            out.push_str(".0");
        }
    }
}

fn invalid() -> Error {
    Error::message("Invalid block entity data.")
}

fn children(out: &mut String, parser: &mut Parser<&[u8]>) -> Result<()> {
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
                children(out, parser)?;
                out.push(close);
            }
            Value::Byte(_, x) => write!(out, "{x}B").unwrap(),
            Value::Short(_, x) => write!(out, "{x}S").unwrap(),
            Value::Int(_, x) => write!(out, "{x}").unwrap(),
            Value::Long(_, x) => write!(out, "{x}L").unwrap(),
            Value::Float(_, x) => {
                decimal(out, x, x.into());
                out.push('F');
            }
            Value::Double(_, x) => {
                decimal(out, x, x);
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

pub(crate) fn append(out: &mut String, data: &[u8]) -> Result<()> {
    // Includes the nesting and array length limits used for schematics.
    nbt::validate(data).map_err(|_| invalid())?;
    let mut parser = Parser::new(data);
    if !matches!(parser.next(), Ok(Value::Compound(_))) {
        return Err(invalid());
    }
    out.push('{');
    children(out, &mut parser)?;
    out.push('}');
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fastnbt::{ByteArray, IntArray, LongArray};
    use serde::Serialize;

    fn render(data: impl Serialize) -> String {
        let mut out = String::new();
        append(&mut out, &fastnbt::to_bytes(&data).unwrap()).unwrap();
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
        assert!(append(&mut String::new(), &[10, 0, 0, 7, 0, 0, 127, 255, 255, 255]).is_err());
    }
}
