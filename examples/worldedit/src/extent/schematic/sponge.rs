// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! SpongeSchematicV3Writer and the block-data part of the Sponge v1–v3
//! readers. The encoded indices run along X, then Z, then Y.
use super::{
    Schematic,
    nbt::{self, invalid},
};
use crate::{Error, Result, math::BlockVector3 as Point, regions::CuboidRegion};
use fastnbt::{ByteArray, IntArray, Value};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use std::{
    collections::{BTreeMap, HashMap},
    io::{Read, Write},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

type Compound = HashMap<String, Value>;

// Official Minecraft 26.4.1 data version. Newer data needs a data fixer.
const DATA_VERSION: i32 = 5141;
const PALETTE_LIMIT: usize = 65_536;

fn io_error(error: std::io::Error) -> Error {
    Error::message(format!("Schematic I/O failed: {error}"))
}

fn vector(p: Point) -> Value {
    Value::IntArray(IntArray::new(vec![p.x, p.y, p.z]))
}

fn point(value: Option<&Value>) -> Result<Point> {
    match value {
        None => Ok(Point::ZERO),
        Some(Value::IntArray(v)) if v.len() == 3 => Ok(Point::new(v[0], v[1], v[2])),
        _ => Err(invalid()),
    }
}

fn compound(value: Option<Value>) -> Result<Compound> {
    match value {
        Some(Value::Compound(v)) => Ok(v),
        _ => Err(invalid()),
    }
}

fn integer(tags: &Compound, key: &str) -> Result<i32> {
    match tags.get(key) {
        Some(Value::Int(v)) => Ok(*v),
        _ => Err(invalid()),
    }
}

fn dimension(tags: &Compound, key: &str) -> Result<i32> {
    match tags.get(key) {
        Some(Value::Short(v)) if *v != 0 => Ok(i32::from(*v as u16)),
        _ => Err(invalid()),
    }
}

fn varint(out: &mut Vec<i8>, mut n: u32) {
    while n >= 128 {
        out.push(((n & 127) | 128) as i8);
        n >>= 7;
    }
    out.push(n as i8);
}

fn unpack(bytes: &[i8], count: usize, palette: usize) -> Result<Vec<u32>> {
    if bytes.len() < count || bytes.len() > 5 * count {
        return Err(invalid());
    }
    let mut cells = Vec::with_capacity(count);
    let (mut value, mut shift) = (0u32, 0);
    for &byte in bytes {
        let byte = byte as u8;
        if shift >= 28 && byte > 15 {
            return Err(invalid());
        }
        value |= u32::from(byte & 127) << shift;
        if byte >= 128 {
            shift += 7;
        } else {
            if value as usize >= palette || cells.len() >= count {
                return Err(invalid());
            }
            cells.push(value);
            value = 0;
            shift = 0;
        }
    }
    if shift != 0 || cells.len() != count {
        return Err(invalid());
    }
    Ok(cells)
}

fn metadata(origin: Point) -> Value {
    let date = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    let we = Compound::from([
        (
            "Version".into(),
            Value::String(env!("CARGO_PKG_VERSION").into()),
        ),
        (
            "EditingPlatform".into(),
            Value::String("rustfabric:fabric".into()),
        ),
        ("Origin".into(), vector(origin)),
    ]);
    Value::Compound(Compound::from([
        ("Date".into(), Value::Long(date)),
        ("WorldEdit".into(), Value::Compound(we)),
    ]))
}

fn encode_blocks(s: &Schematic) -> Result<Value> {
    let mut palette = Compound::new();
    for (i, name) in s.palette.iter().enumerate() {
        if palette.insert(name.clone(), Value::Int(i as i32)).is_some() {
            return Err(invalid());
        }
    }
    let mut data = Vec::with_capacity(s.cells.len());
    for &index in &s.cells {
        varint(&mut data, index);
    }
    let mut entities = Vec::with_capacity(s.entities.len());
    let size = s.region.size();
    for (&i, tag) in &s.entities {
        let x = i % size.x as usize;
        let yz = i / size.x as usize;
        let pos = Point::new(
            x as i32,
            (yz / size.z as usize) as i32,
            (yz % size.z as usize) as i32,
        );
        let raw: Compound = nbt::read(tag)?;
        let id = raw
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(invalid)?
            .to_owned();
        entities.push(Value::Compound(Compound::from([
            ("Id".into(), Value::String(id)),
            ("Pos".into(), vector(pos)),
            ("Data".into(), Value::Compound(raw)),
        ])));
    }
    Ok(Value::Compound(Compound::from([
        ("Palette".into(), Value::Compound(palette)),
        ("Data".into(), Value::ByteArray(ByteArray::new(data))),
        ("BlockEntities".into(), Value::List(entities)),
    ])))
}

pub(super) fn write(s: &Schematic, mut file: impl Write) -> Result<()> {
    let size = s.region.size();
    let dim = |n| {
        u16::try_from(n)
            .map(|n| Value::Short(n as i16))
            .map_err(|_| Error::message("Schematic dimensions cannot exceed 65535 blocks."))
    };
    if s.palette.len() > PALETTE_LIMIT {
        return Err(invalid());
    }
    let schematic = Compound::from([
        ("Version".into(), Value::Int(3)),
        ("DataVersion".into(), Value::Int(DATA_VERSION)),
        ("Metadata".into(), metadata(s.origin)),
        ("Width".into(), dim(size.x)?),
        ("Height".into(), dim(size.y)?),
        ("Length".into(), dim(size.z)?),
        ("Offset".into(), vector(s.region.min() - s.origin)),
        ("Blocks".into(), encode_blocks(s)?),
    ]);
    let root = Compound::from([("Schematic".into(), Value::Compound(schematic))]);
    let mut encoder = GzEncoder::new(&mut file, Compression::default());
    fastnbt::to_writer(&mut encoder, &root)
        .map_err(|_| Error::message("Failed to save schematic."))?;
    encoder.finish().map_err(io_error)?;
    Ok(())
}

fn extent(s: &Compound, version: i32) -> Result<(CuboidRegion, Point)> {
    let size = Point::new(
        dimension(s, "Width")?,
        dimension(s, "Height")?,
        dimension(s, "Length")?,
    );
    let offset = point(s.get("Offset"))?;
    let metadata = match s.get("Metadata") {
        Some(Value::Compound(tags)) => Some(tags),
        _ => None,
    };
    let (min, origin) = if version == 3 {
        let origin = match metadata.and_then(|m| m.get("WorldEdit")) {
            Some(Value::Compound(we)) => point(we.get("Origin"))?,
            _ => Point::ZERO,
        };
        (origin + offset, origin)
    } else {
        let delta = match metadata.filter(|m| m.contains_key("WEOffsetX")) {
            Some(m) => Point::new(
                integer(m, "WEOffsetX")?,
                integer(m, "WEOffsetY")?,
                integer(m, "WEOffsetZ")?,
            ),
            None => Point::ZERO,
        };
        (offset, offset - delta)
    };
    let region = CuboidRegion::new(min, min + (size - Point::new(1, 1, 1)));
    if region.size() != size || (version == 3 && min - origin != offset) {
        return Err(invalid());
    }
    Ok((region, origin))
}

fn decode_palette(map: Compound) -> Result<Vec<String>> {
    if map.is_empty() || map.len() > PALETTE_LIMIT {
        return Err(invalid());
    }
    let mut palette = vec![String::new(); map.len()];
    for (name, id) in map {
        let Value::Int(index) = id else {
            return Err(invalid());
        };
        let slot = palette.get_mut(index as usize).ok_or_else(invalid)?;
        if name.is_empty() || !slot.is_empty() {
            return Err(invalid());
        }
        *slot = name;
    }
    Ok(palette)
}

fn decode_entities(
    tags: Option<Value>,
    region: CuboidRegion,
    version: i32,
) -> Result<BTreeMap<usize, Arc<[u8]>>> {
    let mut entities = BTreeMap::new();
    let mut payload = 0;
    let Some(tags) = tags else {
        return Ok(entities);
    };
    let Value::List(list) = tags else {
        return Err(invalid());
    };
    if list.len() > region.checked_len()? {
        return Err(invalid());
    }
    for tag in list {
        let mut entity = compound(Some(tag))?;
        let pos = entity.remove("Pos").ok_or_else(invalid)?;
        let local = point(Some(&pos))?;
        let at = region.min() + local;
        let index = region
            .index(at)
            .filter(|_| at - region.min() == local)
            .ok_or_else(invalid)?;
        let Some(Value::String(id)) = entity.remove("Id") else {
            return Err(invalid());
        };
        let mut data = if version == 3 {
            entity
                .remove("Data")
                .map(|v| compound(Some(v)))
                .transpose()?
                .unwrap_or_default()
        } else {
            entity
        };
        for key in ["x", "y", "z"] {
            data.remove(key);
        }
        data.insert("id".into(), Value::String(id));
        let bytes = fastnbt::to_bytes(&data).map_err(|_| invalid())?;
        payload += 8 + bytes.len();
        if payload > fabric::server::blocks::MAX_ENTITY_BYTES
            || entities.insert(index, Arc::from(bytes)).is_some()
        {
            return Err(invalid());
        }
    }
    Ok(entities)
}

pub(super) fn read(input: impl Read) -> Result<Schematic> {
    let mut bytes = Vec::new();
    GzDecoder::new(input)
        .take(nbt::BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(io_error)?;
    let mut root: Compound = nbt::read(&bytes)?;
    let mut s = match root.remove("Schematic") {
        Some(v) => compound(Some(v))?,
        None => root,
    };
    let version = integer(&s, "Version")?;
    if !(1..=3).contains(&version) {
        return Err(Error::message(format!(
            "This schematic version is currently not supported. Version: {version}."
        )));
    }
    if version >= 2 && integer(&s, "DataVersion")? > DATA_VERSION {
        return Err(Error::message(
            "Schematic data is newer than this Minecraft version.",
        ));
    }
    let (region, origin) = extent(&s, version)?;
    let len = region.checked_len()?;
    let mut blocks = if version == 3 {
        compound(s.remove("Blocks"))?
    } else {
        s
    };
    let palette = decode_palette(compound(blocks.remove("Palette"))?)?;
    let data = blocks.remove(if version == 3 { "Data" } else { "BlockData" });
    let Some(Value::ByteArray(raw)) = data else {
        return Err(invalid());
    };
    let cells = unpack(&raw, len, palette.len())?;
    let tags = blocks
        .remove("BlockEntities")
        .or_else(|| blocks.remove("TileEntities"));
    let entities = decode_entities(tags, region, version)?;
    Ok(Schematic {
        region,
        origin,
        palette,
        cells,
        entities,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn continuation_bytes_preserve_large_ids_and_reject_bad_counts() {
        let input = [0, 127, 128, 255, 16383, 16384, 65535];
        let mut bytes = Vec::new();
        for &id in &input {
            varint(&mut bytes, id);
        }
        assert_eq!(unpack(&bytes, input.len(), 65536).unwrap(), input);
        for values in [
            &[1][..],
            &[0, 0],
            &[-128],
            &[-128, -128, -128, -128, 16],
            &[0, -128],
        ] {
            assert!(unpack(values, 1, 1).is_err());
        }
    }

    #[test]
    fn palette_ids_must_be_a_dense_permutation() {
        for second in [-1, 0, 2] {
            assert!(
                decode_palette(Compound::from([
                    ("stone".into(), Value::Int(0)),
                    ("air".into(), Value::Int(second))
                ]))
                .is_err()
            );
        }
    }
}
