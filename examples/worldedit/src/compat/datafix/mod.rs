// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! WorldEdit's pre-1.13 converter runs before the game's current schema chain.
//! The selected converter versions are (source, target]. Inspect nested records
//! after local conversion, applying the same bounds to each child.

mod bridge;
mod entity;
mod inspect;
mod item;
mod keys;
#[cfg(test)]
mod tests;

use fastnbt::Value;
use std::collections::HashMap;
use std::io::{self, Write};

type Compound = HashMap<String, Value>;
type Result<T> = std::result::Result<T, Fault>;
const LIMIT: usize = 16 << 20;
const MAX_RECORDS: usize = 1 << 16;

#[derive(Debug, PartialEq)]
enum Fault {
    Invalid,
    Identifier(String),
    Missing,
    BadIndex,
    Uuid(String),
    ClassCast,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Level,
    Player,
    Chunk,
    Tile,
    Entity,
    Item,
    Options,
    Structure,
}

// Names in the public JVM enum are fixed. Checked before accepting any data.
impl Kind {
    fn from_index(index: i32) -> Result<Self> {
        use Kind::*;
        [Level, Player, Chunk, Tile, Entity, Item, Options, Structure]
            .get(index as usize)
            .copied()
            .ok_or(Fault::Invalid)
    }
}

trait Services {
    fn component(&mut self, text: &str) -> Result<String>;
    fn profession(&mut self) -> Result<i32>;
}

struct Migration<'a> {
    source: i32,
    target: i32,
    remaining: usize,
    text_remaining: usize,
    services: &'a mut dyn Services,
}

impl Migration<'_> {
    fn applies(&self, version: i32) -> bool {
        self.source < version && self.target >= version
    }

    fn component(&mut self, input: &str) -> Result<String> {
        // Long lists of empty pages can otherwise trigger a JVM callback for
        // every empty record in the NBT framing budget. Bound both the number
        // of callbacks and their retained output before final serialization.
        self.remaining = self.remaining.checked_sub(1).ok_or(Fault::Invalid)?;
        let output = self.services.component(input)?;
        self.text_remaining = self
            .text_remaining
            .checked_sub(output.len())
            .ok_or(Fault::Invalid)?;
        Ok(output)
    }

    fn convert(&mut self, kind: Kind, tag: &mut Compound, depth: usize) -> Result<()> {
        if depth >= 64 || self.remaining == 0 {
            return Err(Fault::Invalid);
        }
        self.remaining -= 1;
        match kind {
            Kind::Entity => self.entity(tag)?,
            Kind::Item => self.item(tag)?,
            Kind::Tile => self.tile(tag)?,
            Kind::Chunk if self.applies(1125) => self.beds(tag)?,
            Kind::Options => {
                if self.applies(505) {
                    put(tag, "useVbo", "true");
                }
                if self.applies(816)
                    && let Some(lang) = text(tag, "lang")
                {
                    put(tag, "lang", lang.to_lowercase());
                }
            }
            _ => {}
        }
        self.inspect(kind, tag, depth + 1)
    }
}

fn migrate(
    kind: i32,
    source: i32,
    target: i32,
    input: &[u8],
    services: &mut dyn Services,
) -> Result<Vec<u8>> {
    use crate::extent::schematic::nbt;
    let kind = Kind::from_index(kind)?;
    if source >= target || target > 1343 || input.len() > LIMIT {
        return Err(Fault::Invalid);
    }
    nbt::validate(input).map_err(|_| Fault::Invalid)?;
    let options = fastnbt::DeOpts::new().max_seq_len(LIMIT);
    let mut root: Compound =
        fastnbt::from_bytes_with_opts(input, options).map_err(|_| Fault::Invalid)?;
    Migration {
        source,
        target,
        remaining: MAX_RECORDS,
        text_remaining: LIMIT,
        services,
    }
    .convert(kind, &mut root, 0)?;
    let mut result = Output(Vec::with_capacity(input.len()));
    fastnbt::to_writer(&mut result, &root).map_err(|_| Fault::Invalid)?;
    nbt::validate(&result.0).map_err(|_| Fault::Invalid)?;
    Ok(result.0)
}

struct Output(Vec<u8>);

impl Write for Output {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if buf.len() > LIMIT - self.0.len() {
            return Err(io::Error::other("Legacy data too large"));
        }
        self.0.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn text<'a>(tag: &'a Compound, key: &str) -> Option<&'a str> {
    match tag.get(key)? {
        Value::String(s) => Some(s),
        _ => None,
    }
}

fn put(tag: &mut Compound, key: &str, value: impl Into<String>) {
    tag.insert(key.into(), Value::String(value.into()));
}

fn number(tag: &Compound, key: &str) -> Option<i32> {
    match tag.get(key)? {
        Value::Byte(n) => Some(i32::from(*n)),
        Value::Short(n) => Some(i32::from(*n)),
        Value::Int(n) => Some(*n),
        Value::Long(n) => Some(*n as i32),
        Value::Float(n) => Some(n.floor() as i32),
        Value::Double(n) => Some(n.floor() as i32),
        _ => None,
    }
}

fn compound<'a>(tag: &'a mut Compound, key: &str) -> Option<&'a mut Compound> {
    match tag.get_mut(key)? {
        Value::Compound(v) => Some(v),
        _ => None,
    }
}

fn take(tag: &mut Compound, key: &str) -> Compound {
    match tag.remove(key) {
        Some(Value::Compound(t)) => t,
        _ => Compound::new(),
    }
}

fn list<'a>(tag: &'a mut Compound, key: &str) -> &'a mut [Value] {
    match tag.get_mut(key) {
        Some(Value::List(v)) => v,
        _ => &mut [],
    }
}

// Inspectors compare parsed resource identifiers. Only a missing namespace
// defaults to minecraft. Unknown valid namespaces remain opaque.
fn vanilla(id: &str) -> Result<&str> {
    let (ns, path) = id.split_once(':').unwrap_or(("", id));
    let valid = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit() || b"-_.".contains(&c);
    if !ns.bytes().all(valid) || !path.bytes().all(|c| valid(c) || c == b'/') {
        return Err(Fault::Identifier(id.into()));
    }
    Ok(if matches!(ns, "" | "minecraft") {
        path
    } else {
        ""
    })
}
