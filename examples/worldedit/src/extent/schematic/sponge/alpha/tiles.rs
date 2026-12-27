// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! MCEdit tile records carry both block state and block entity data.
//! Apply legacycompat before the platform sees the 1.13.2 payload.
use super::{Compound, CuboidRegion, PALETTE_LIMIT, Result, Schematic, Value, integer, invalid};
use crate::function::split_state;
use fabric::server::blocks::MAX_ENTITY_BYTES;
use std::collections::{BTreeMap, HashMap, hash_map::Entry};

mod legacy;
#[cfg(test)]
mod tests;

type Tiles = BTreeMap<usize, Compound>;

/// Validate the local address before using the X,Z,Y stride. A large X
/// must not index the next Z row or overflow an absolute coordinate.
pub(super) fn read(raw: Option<Value>, region: CuboidRegion) -> Result<Tiles> {
    let Some(raw) = raw else {
        return Ok(Tiles::new());
    };
    let Value::List(rows) = raw else {
        return Err(invalid());
    };
    if rows.len() > region.checked_len()? {
        return Err(invalid());
    }
    let size = region.size();
    let mut records = Tiles::new();
    for row in rows {
        let Value::Compound(mut data) = row else {
            return Err(invalid());
        };
        if !matches!(data.get("id"),Some(Value::String(id)) if !id.is_empty() && !id.contains('\0'))
        {
            return Err(invalid());
        }
        let mut local = |key: &str, bound: i32| -> Result<usize> {
            let v = integer(&data, key)?;
            data.remove(key);
            if !(0..bound).contains(&v) {
                return Err(invalid());
            }
            Ok(v as usize)
        };
        let x = local("x", size.x)?;
        let y = local("y", size.y)?;
        let z = local("z", size.z)?;
        let row = (y * size.z as usize + z) * size.x as usize + x;
        if records.insert(row, data).is_some() {
            return Err(invalid());
        }
    }
    Ok(records)
}

// A tile can be retained as it is, change its block state, or be fully
// represented by a modern state (flower pots and notes).
enum Change {
    Keep,
    Replace(String),
    Flatten(String),
}

/// Resolve old flower variants through the same active LegacyMapper used
/// for block numbers. One compact lookup covers every distinct metadata pair.
fn plants(
    clip: &Schematic,
    tiles: &Tiles,
    mut names: impl FnMut(&[[i32; 2]]) -> Result<String>,
) -> Result<HashMap<[i32; 2], String>> {
    let mut keys = std::collections::BTreeSet::new();
    for (&index, tile) in tiles {
        if split_state(&clip.palette[clip.cells[index] as usize]).0 == "minecraft:flower_pot"
            && let Some(key) = legacy::plant(tile)?
        {
            keys.insert(key);
        }
    }
    if keys.is_empty() {
        return Ok(HashMap::new());
    }
    // Four legacy IDs and at most sixteen data values per ID.
    let keys: Vec<_> = keys.into_iter().collect();
    let raw = names(&keys)?;
    let mut lines = raw.split_terminator('\n');
    let mut plants = HashMap::with_capacity(keys.len());
    for key in keys {
        let line = lines.next().filter(|s| !s.is_empty()).ok_or_else(invalid)?;
        let name = split_state(line)
            .0
            .strip_prefix("minecraft:")
            .ok_or_else(invalid)?;
        plants.insert(key, name.to_owned());
    }
    if lines.next().is_some() || !raw.ends_with('\n') {
        return Err(invalid());
    }
    Ok(plants)
}

pub(super) fn apply(
    clip: &mut Schematic,
    tiles: Tiles,
    names: impl FnMut(&[[i32; 2]]) -> Result<String>,
) -> Result<()> {
    if tiles.is_empty() {
        return Ok(());
    }
    let plants = plants(clip, &tiles, names)?;
    let mut states = HashMap::new();
    let mut names_left = (8usize << 20)
        .checked_sub(clip.palette.iter().map(String::len).sum())
        .ok_or_else(invalid)?;
    let mut tag_bytes = MAX_ENTITY_BYTES;
    for (row, mut tag) in tiles {
        let state = &clip.palette[clip.cells[row] as usize];
        let update = legacy::convert(state, &mut tag, &plants)?;
        let flatten = matches!(update, Change::Flatten(_));
        if let Change::Replace(next) | Change::Flatten(next) = update {
            let entry = match states.entry(next) {
                Entry::Occupied(entry) => *entry.get(),
                Entry::Vacant(entry) => {
                    if clip.palette.len() >= PALETTE_LIMIT || entry.key().len() > u16::MAX as usize
                    {
                        return Err(invalid());
                    }
                    names_left = names_left
                        .checked_sub(entry.key().len())
                        .ok_or_else(invalid)?;
                    let value = clip.palette.len() as u32;
                    clip.palette.push(entry.key().clone());
                    entry.insert(value);
                    value
                }
            };
            clip.cells[row] = entry;
        }
        if !flatten {
            let encoded = fastnbt::to_bytes(&tag).map_err(|_| invalid())?;
            tag_bytes = tag_bytes
                .checked_sub(encoded.len() + 8)
                .ok_or_else(invalid)?;
            clip.entities.insert(row, encoded.into());
        }
    }
    Ok(())
}
