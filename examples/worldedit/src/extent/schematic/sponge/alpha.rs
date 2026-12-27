// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! MCEditSchematicReader. Decode each old block number in X,Z,Y order.
//! Resolve the compact palette once, including the data-zero fallbacks.
mod tiles;

use super::{
    Compound, CuboidRegion, Error, PALETTE_LIMIT, Point, Result, Schematic, Value, integer,
    invalid, v2,
};
use fabric::{
    java::{JObject, Java},
    server::commands::Context,
};
use std::collections::{HashMap, hash_map::Entry};

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.AlphaPalette",
    name = "names",
    descriptor = "([I)Ljava/lang/String;"
)]
fn lookup(java: &mut Java, pairs: &JObject<'_>) -> fabric::Result<String> {}

pub(super) fn names(java: &mut Java, pairs: &[[i32; 2]]) -> fabric::Result<String> {
    let ids = java.env.new_int_array(pairs.len() * 2)?;
    ids.set_region(java.env, 0, pairs.as_flattened())?;
    lookup(java, &ids)
}

pub(super) fn load(source: &mut Context, tags: Compound) -> Result<Schematic> {
    let mut clip = read(tags, |pairs| {
        Ok(source.with_level_java(|java, _| names(java, pairs))?)
    })?;
    super::upgrade::alpha(source, &mut clip)?;
    Ok(clip)
}

pub(super) fn bounds(tags: &Compound) -> Result<(CuboidRegion, Point)> {
    let dimension = |key: &str| match tags.get(key) {
        Some(Value::Short(n)) if *n > 0 => Ok(i32::from(*n) - 1),
        _ => Err(invalid()),
    };
    let last = Point::new(
        dimension("Width")?,
        dimension("Height")?,
        dimension("Length")?,
    );
    let (min, origin) = if [
        "WEOriginX",
        "WEOriginY",
        "WEOriginZ",
        "WEOffsetX",
        "WEOffsetY",
        "WEOffsetZ",
    ]
    .iter()
    .all(|key| tags.contains_key(*key))
    {
        let min = Point::new(
            integer(tags, "WEOriginX")?,
            integer(tags, "WEOriginY")?,
            integer(tags, "WEOriginZ")?,
        );
        let offset = Point::new(
            integer(tags, "WEOffsetX")?,
            integer(tags, "WEOffsetY")?,
            integer(tags, "WEOffsetZ")?,
        );
        (min, v2::difference(min, offset)?)
    } else {
        (Point::ZERO, Point::ZERO)
    };
    let max = min + last;
    if v2::difference(max, min)? != last {
        return Err(invalid());
    }
    Ok((CuboidRegion::new(min, max), origin))
}

fn numbers(tags: &mut Compound, count: usize) -> Result<(Vec<[i32; 2]>, Vec<u32>)> {
    let Some(Value::ByteArray(blocks)) = tags.remove("Blocks") else {
        return Err(invalid());
    };
    let Some(Value::ByteArray(data)) = tags.remove("Data") else {
        return Err(invalid());
    };
    let extra = match tags.get("AddBlocks") {
        None => &[][..],
        Some(Value::ByteArray(extra)) if extra.len() <= count.div_ceil(2) => &extra[..],
        _ => return Err(invalid()),
    };
    if blocks.len() != count || data.len() != count {
        return Err(invalid());
    }
    let mut lookup = HashMap::new();
    let mut palette = Vec::new();
    let mut cells = Vec::new();
    cells.try_reserve_exact(count).map_err(|_| invalid())?;
    for (i, (&block, &state)) in blocks.iter().zip(data.iter()).enumerate() {
        let high = extra.get(i / 2).copied().unwrap_or(0) as u8;
        let high = if i % 2 == 0 { high & 15 } else { high >> 4 };
        let id = i32::from(block as u8) | (i32::from(high) << 8);
        // MCEdit treats the block ID as unsigned but passes the data
        // byte to LegacyMapper with Java's signed byte promotion.
        let key = [id, i32::from(state)];
        let index = match lookup.entry(key) {
            Entry::Occupied(entry) => *entry.get(),
            Entry::Vacant(entry) => {
                if palette.len() >= PALETTE_LIMIT {
                    return Err(invalid());
                }
                let index = palette.len() as u32;
                entry.insert(index);
                palette.push(key);
                index
            }
        };
        cells.push(index);
    }
    Ok((palette, cells))
}

fn resolve(
    keys: &[[i32; 2]],
    mut names: impl FnMut(&[[i32; 2]]) -> Result<String>,
) -> Result<Vec<String>> {
    let mut budget = 8usize << 20;
    let mut batch = |keys: &[[i32; 2]]| -> Result<Vec<String>> {
        let mut output = Vec::with_capacity(keys.len());
        for page in keys.chunks(1024) {
            let raw = names(page)?;
            budget = budget.checked_sub(raw.len()).ok_or_else(invalid)?;
            let mut lines = raw.split_terminator('\n');
            for _ in page {
                output.push(lines.next().ok_or_else(invalid)?.to_owned());
            }
            if lines.next().is_some() || !raw.ends_with('\n') {
                return Err(invalid());
            }
        }
        Ok(output)
    };
    let mut palette = batch(keys)?;
    let mut defaults = HashMap::new();
    let mut fallbacks = Vec::new();
    for (state, &[id, data]) in palette.iter().zip(keys) {
        if state.is_empty() && data != 0 {
            defaults.entry(id).or_insert_with(|| {
                fallbacks.push([id, 0]);
                fallbacks.len() - 1
            });
        }
    }
    let fallback = batch(&fallbacks)?;
    let mut retained = 8usize << 20;
    for (state, &[id, data]) in palette.iter_mut().zip(keys) {
        if state.is_empty() && data != 0 {
            retained = retained
                .checked_sub(fallback[defaults[&id]].len())
                .ok_or_else(invalid)?;
            state.clone_from(&fallback[defaults[&id]]);
        } else {
            retained = retained.checked_sub(state.len()).ok_or_else(invalid)?;
        }
        if state.is_empty() {
            // Dropping an unresolved block would overwrite the destination
            // with air during a later paste. Keep the current clipboard.
            return Err(Error::message(format!("Unknown legacy block {id}:{data}.")));
        }
    }
    Ok(palette)
}

pub(super) fn read(
    mut tags: Compound,
    mut names: impl FnMut(&[[i32; 2]]) -> Result<String>,
) -> Result<Schematic> {
    if tags.get("Materials").and_then(Value::as_str) != Some("Alpha") {
        return Err(invalid());
    }
    if let Some(value) = tags.get("BlockEntities")
        && !matches!(value,Value::List(rows) if rows.is_empty())
    {
        return Err(Error::message(
            "Unexpected BlockEntities field in MCEdit schematic.",
        ));
    }
    let occupants = super::occupants::alpha(tags.remove("Entities"))?;
    let (region, origin) = bounds(&tags)?;
    let (keys, cells) = numbers(&mut tags, region.checked_len()?)?;
    let tiles = tiles::read(tags.remove("TileEntities"), region)?;
    let palette = resolve(&keys, &mut names)?;
    let mut clip = Schematic {
        region,
        origin,
        palette,
        cells,
        entities: Default::default(),
        occupants,
        biomes: None,
    };
    tiles::apply(&mut clip, tiles, names)?;
    Ok(clip)
}

#[cfg(test)]
mod tests;
