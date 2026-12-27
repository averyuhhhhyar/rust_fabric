// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! ReaderUtil upgrades each palette entry or inert tag once, before the
//! new clipboard can become visible. Never send a cell volume across JNI.
use super::{Biome, Compound, Schematic, Target, Value, invalid, nbt};
use crate::{
    Result,
    extent::entities::{BUDGET, Stored},
};
use fabric::{
    java::{JByteArray, JObject, Java},
    server::{blocks::MAX_ENTITY_BYTES, commands::Context},
};
use std::sync::Arc;

pub(super) const MC_1_13_2: i32 = 1631;

const ROWS: usize = 512;
const TARGET: usize = 512 << 10;
const MAX_PAGE: usize = 16 << 20;
const MAX_TRANSFER: usize = 64 << 20;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
#[repr(i32)]
pub(super) enum Kind {
    State = 0,
    Biome = 1,
    BlockEntity = 2,
    Entity = 3,
}

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.SchematicUpgrade",
    name = "apply",
    descriptor = "(II[BLjava/lang/Object;)[B"
)]
fn upgrade<'a>(
    java: &mut Java<'_, 'a>,
    version: i32,
    kind: i32,
    rows: &JObject<'a>,
    supplied: &JObject<'a>,
) -> fabric::Result<JObject<'a>> {
}

pub(super) fn run(source: &mut Context, version: i32, clip: &mut Schematic) -> Result<()> {
    convert(clip, |kind, bytes| send(source, version, kind, bytes))
}

// Alpha maps numeric blocks directly to the current registry. Only the
// legacy tile payloads pass through the 1.13.2 compatibility boundary.
// MCEditSchematicReader sends entity compounds through the entire chain.
pub(super) fn alpha(source: &mut Context, clip: &mut Schematic) -> Result<()> {
    alpha_using(clip, |version, kind, bytes| {
        send(source, version, kind, bytes)
    })
}

pub(super) fn alpha_using(
    clip: &mut Schematic,
    mut page: impl FnMut(i32, Kind, &[u8]) -> Result<Vec<u8>>,
) -> Result<()> {
    let min = clip.region.min();
    Transfer::new(|kind, bytes: &[u8]| page(MC_1_13_2, kind, bytes)).tiles(clip, Some(min))?;
    Transfer::new(|kind, bytes: &[u8]| page(-1, kind, bytes)).entities(clip, true)
}

fn send(source: &mut Context, version: i32, kind: Kind, bytes: &[u8]) -> Result<Vec<u8>> {
    // Give each page its own local-reference frame on the command thread.
    Ok(source.with_level_java(|java, _| invoke(java, version, kind, bytes, &JObject::null()))?)
}

pub(super) fn invoke(
    java: &mut Java,
    version: i32,
    kind: Kind,
    bytes: &[u8],
    supplied: &JObject,
) -> fabric::Result<Vec<u8>> {
    let rows = java.env.byte_array_from_slice(bytes)?;
    let fixer = java.env.new_local_ref(supplied)?;
    let fixed = upgrade(java, version, kind as i32, &rows, &fixer)?;
    let output = java.env.cast_local::<JByteArray>(fixed)?;
    java.env.convert_byte_array(&output)
}

fn name(bytes: &[u8]) -> Result<&str> {
    let s = std::str::from_utf8(bytes).map_err(|_| invalid())?;
    if s.len() > u16::MAX as usize || s.is_empty() || s.contains('\0') {
        return Err(invalid());
    }
    Ok(s)
}

fn tag(raw: &[u8]) -> Result<Compound> {
    let data: Compound = nbt::read(raw)?;
    if !matches!(data.get("id"),Some(Value::String(id)) if !id.is_empty()) {
        return Err(invalid());
    }
    Ok(data)
}

fn convert(s: &mut Schematic, send: impl FnMut(Kind, &[u8]) -> Result<Vec<u8>>) -> Result<()> {
    convert_for(Target::Command, s, send)
}

pub(super) fn convert_for(
    target: Target,
    s: &mut Schematic,
    send: impl FnMut(Kind, &[u8]) -> Result<Vec<u8>>,
) -> Result<()> {
    let mut transfer = Transfer::new(send);
    transfer.page(
        Kind::State,
        &mut s.palette,
        |state| Ok(state.as_bytes().to_vec()),
        |state, bytes| {
            *state = name(bytes)?.to_owned();
            Ok(())
        },
    )?;
    if target == Target::Clipboard {
        // Both Sponge readers visit tiles before biomes. The detached
        // result retains the exact coordinates returned by the fixer.
        transfer.tiles(s, Some(super::Point::ZERO))?;
    }
    if let Some(b) = &mut s.biomes {
        let volume = Arc::make_mut(b);
        transfer.page(
            Kind::Biome,
            &mut volume.palette,
            |biome| Ok(biome.key().as_bytes().to_vec()),
            |biome, bytes| {
                *biome = Biome::from_key(name(bytes)?).ok_or_else(invalid)?;
                Ok(())
            },
        )?;
        // A rename can merge two previously distinct keys. Preserve the
        // first index and make the palette dense again for the next save.
        let mut ids = std::collections::HashMap::new();
        let mut translation = Vec::with_capacity(volume.palette.len());
        volume.palette.retain(|biome| {
            let next = ids.len() as u32;
            let id = *ids.entry(biome.clone()).or_insert(next);
            translation.push(id);
            id == next
        });
        if translation.len() != volume.palette.len() {
            for cell in &mut volume.cells {
                *cell = translation[*cell as usize];
            }
        }
    }
    if target == Target::Command {
        transfer.tiles(s, None)?;
    }
    transfer.entities(s, false)
}

struct Transfer<F> {
    send: F,
    input: usize,
    output: usize,
}

fn take<'a>(bytes: &mut &'a [u8]) -> Result<&'a [u8]> {
    let (length, rest) = bytes.split_first_chunk::<4>().ok_or_else(invalid)?;
    let len = u32::from_be_bytes(*length) as usize;
    if len == 0 {
        return Err(invalid());
    }
    let (record, rest) = rest.split_at_checked(len).ok_or_else(invalid)?;
    *bytes = rest;
    Ok(record)
}

impl<F: FnMut(Kind, &[u8]) -> Result<Vec<u8>>> Transfer<F> {
    fn new(send: F) -> Self {
        Self {
            send,
            input: MAX_TRANSFER,
            output: MAX_TRANSFER,
        }
    }

    // ReaderUtil restores absolute positions for Sponge; MCEditSchematicReader
    // passes positions relative to the schematic minimum to the data fixer.
    fn tiles(&mut self, s: &mut Schematic, origin: Option<super::Point>) -> Result<()> {
        let mut remaining = MAX_ENTITY_BYTES;
        self.page(
            Kind::BlockEntity,
            &mut s.entities,
            |(i, raw)| {
                let p = s.region.point_at(**i) - origin.unwrap_or(super::Point::ZERO);
                let mut data = tag(raw)?;
                for (key, n) in [("x", p.x), ("y", p.y), ("z", p.z)] {
                    data.insert(key.into(), Value::Int(n));
                }
                fastnbt::to_bytes(&data).map_err(|_| invalid())
            },
            |(_, raw), bytes| {
                let mut data = tag(bytes)?;
                // Strip coordinates only for live Sponge commands. Alpha
                // preserves its relative coordinates until holder().
                if origin.is_none() {
                    for key in ["x", "y", "z"] {
                        data.remove(key);
                    }
                }
                let encoded = fastnbt::to_bytes(&data).map_err(|_| invalid())?;
                remaining = remaining
                    .checked_sub(encoded.len() + 8)
                    .ok_or_else(invalid)?;
                *raw = encoded.into();
                Ok(())
            },
        )
    }

    fn entities(&mut self, s: &mut Schematic, alpha: bool) -> Result<()> {
        let mut remaining = BUDGET;
        self.page(
            Kind::Entity,
            &mut s.occupants,
            |entry| Ok(entry.raw().2.to_vec()),
            |entry, bytes| {
                remaining = remaining
                    .checked_sub(bytes.len() + 56)
                    .ok_or_else(invalid)?;
                let data = tag(bytes)?;
                let position = if alpha {
                    super::occupants::upgraded_position(&data)?
                } else {
                    entry.raw().0
                };
                *entry = Stored::new(position, super::occupants::rotation(&data)?, bytes.into());
                Ok(())
            },
        )
    }

    fn page<T>(
        &mut self,
        kind: Kind,
        items: impl IntoIterator<Item = T>,
        load: impl Fn(&T) -> Result<Vec<u8>>,
        mut store: impl FnMut(T, &[u8]) -> Result<()>,
    ) -> Result<()> {
        let mut items = items.into_iter();
        let mut frame = Vec::new();
        let mut targets = Vec::new();
        let mut queued = None;
        loop {
            while frame.len() < TARGET && targets.len() < ROWS {
                let (item, row) = if let Some(pair) = queued.take() {
                    pair
                } else if let Some(item) = items.next() {
                    let row = load(&item)?;
                    (item, row)
                } else {
                    break;
                };
                if row.is_empty() || row.len() > MAX_PAGE - 4 {
                    return Err(invalid());
                }
                if frame.len() + 4 + row.len() > MAX_PAGE {
                    queued = Some((item, row));
                    break;
                }
                frame.extend_from_slice(&(row.len() as u32).to_be_bytes());
                frame.extend_from_slice(&row);
                targets.push(item);
            }
            if frame.is_empty() {
                return Ok(());
            }
            self.input = self.input.checked_sub(frame.len()).ok_or_else(invalid)?;
            let answer = (self.send)(kind, &frame)?;
            if answer.len() > MAX_PAGE {
                return Err(invalid());
            }
            self.output = self.output.checked_sub(answer.len()).ok_or_else(invalid)?;
            let mut bytes = answer.as_slice();
            for item in targets.drain(..) {
                store(item, take(&mut bytes)?)?;
            }
            if !bytes.is_empty() {
                return Err(invalid());
            }
            frame.clear();
        }
    }
}

#[cfg(test)]
mod tests;
