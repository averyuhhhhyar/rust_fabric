// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! MCEdit Alpha and Sponge v1–v3 readers and Sponge v2/v3 writers. The encoded indices run along X, then Z, then Y.
use super::{
    BiomeVolume, Schematic, Sponge,
    nbt::{self, invalid},
};
use crate::{Error, Result, math::BlockVector3 as Point, regions::CuboidRegion};
use fabric::server::biomes::Biome;
use fastnbt::{ByteArray, IntArray, Value};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use std::{
    collections::{BTreeMap, HashMap},
    io::{Read, Write},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

mod alpha;
mod occupants;
mod streams;
mod upgrade;
mod v2;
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

fn encode_palette<'a>(names: impl Iterator<Item = &'a str>, cells: &[u32]) -> Result<Compound> {
    let mut palette = Compound::new();
    for (i, name) in names.enumerate() {
        if i >= PALETTE_LIMIT
            || palette
                .insert(name.to_owned(), Value::Int(i as i32))
                .is_some()
        {
            return Err(invalid());
        }
    }
    let mut data = Vec::with_capacity(cells.len());
    for &index in cells {
        if index as usize >= palette.len() {
            return Err(invalid());
        }
        varint(&mut data, index);
    }
    Ok(Compound::from([
        ("Palette".into(), Value::Compound(palette)),
        ("Data".into(), Value::ByteArray(ByteArray::new(data))),
    ]))
}

fn encode_blocks(s: &Schematic, format: Sponge) -> Result<Compound> {
    let mut blocks = encode_palette(s.palette.iter().map(String::as_str), &s.cells)?;
    let mut entities = Vec::with_capacity(s.entities.len());
    let size = s.region.size();
    for (&i, tag) in &s.entities {
        if i >= s.cells.len() {
            return Err(invalid());
        }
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
        let mut row = match format {
            Sponge::V2 => {
                let mut data = raw;
                for key in ["id", "x", "y", "z"] {
                    data.remove(key);
                }
                data
            }
            Sponge::V3 => Compound::from([("Data".into(), Value::Compound(raw))]),
        };
        row.insert("Id".into(), Value::String(id));
        row.insert("Pos".into(), vector(pos));
        entities.push(Value::Compound(row));
    }
    blocks.insert("BlockEntities".into(), Value::List(entities));
    Ok(blocks)
}

pub(super) fn write(s: &Schematic, format: Sponge, mut file: impl Write) -> Result<()> {
    let mut encoder = GzEncoder::new(&mut file, Compression::default());
    write_root(s, format, DATA_VERSION, &mut encoder)?;
    encoder.finish().map_err(io_error)?;
    Ok(())
}

fn write_root(s: &Schematic, format: Sponge, version: i32, mut output: impl Write) -> Result<()> {
    let size = s.region.size();
    let dim = |n| {
        u16::try_from(n)
            .map(|n| Value::Short(n as i16))
            .map_err(|_| Error::message("Schematic dimensions cannot exceed 65535 blocks."))
    };
    if s.cells.len() != s.region.checked_len()? {
        return Err(invalid());
    }
    let mut schematic = Compound::from([
        ("Version".into(), Value::Int(format as i32)),
        ("DataVersion".into(), Value::Int(version)),
        ("Width".into(), dim(size.x)?),
        ("Height".into(), dim(size.y)?),
        ("Length".into(), dim(size.z)?),
    ]);
    if s.biomes
        .as_ref()
        .is_some_and(|v| v.cells.len() != s.cells.len())
    {
        return Err(invalid());
    }
    if !s.occupants.is_empty() {
        let base = (format == Sponge::V3).then_some(s.region.min());
        schematic.insert("Entities".into(), occupants::encode(&s.occupants, base)?);
    }
    let blocks = encode_blocks(s, format)?;
    match format {
        Sponge::V2 => {
            v2::populate(s, &mut schematic, blocks)?;
            let options = fastnbt::SerOpts::new().root_name("Schematic");
            fastnbt::to_writer_with_opts(&mut output, &schematic, options)
        }
        Sponge::V3 => {
            schematic.insert("Metadata".into(), metadata(s.origin));
            schematic.insert("Offset".into(), vector(s.region.min() - s.origin));
            schematic.insert("Blocks".into(), Value::Compound(blocks));
            if let Some(volume) = &s.biomes {
                let tags = encode_palette(volume.palette.iter().map(Biome::key), &volume.cells)?;
                schematic.insert("Biomes".into(), Value::Compound(tags));
            }
            let root = Compound::from([("Schematic".into(), Value::Compound(schematic))]);
            fastnbt::to_writer(&mut output, &root)
        }
    }
    .map_err(|_| Error::message("Failed to save schematic."))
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
        (offset, v2::difference(offset, delta)?)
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

fn decode_biomes(
    s: &mut Compound,
    version: i32,
    region: CuboidRegion,
) -> Result<Option<BiomeVolume>> {
    let (palette, data) = match version {
        2 if s.contains_key("BiomeData") => {
            let palette = compound(s.remove("BiomePalette"))?;
            if integer(s, "BiomePaletteMax")? as usize != palette.len() {
                return Err(invalid());
            }
            (palette, s.remove("BiomeData"))
        }
        3 if s.contains_key("Biomes") => {
            let mut container = compound(s.remove("Biomes"))?;
            (
                compound(container.remove("Palette"))?,
                container.remove("Data"),
            )
        }
        _ => return Ok(None),
    };
    let palette: Vec<_> = decode_palette(palette)?
        .into_iter()
        .map(|key| Biome::from_key(&key).ok_or_else(invalid))
        .collect::<Result<_>>()?;
    let Some(Value::ByteArray(raw)) = data else {
        return Err(invalid());
    };
    // Version 2 stores one value per X,Z column. Version 3 uses all
    // three axes, with X varying fastest and Y slowest, as do blocks.
    let layers = if version == 2 {
        region.size().y as usize
    } else {
        1
    };
    let len = region.checked_len()?;
    let mut cells = unpack(&raw, len / layers, palette.len())?;
    if layers > 1 {
        cells = cells.repeat(layers);
    }
    Ok(Some(BiomeVolume { palette, cells }))
}

// A detached clipboard exposes absolute tile coordinates and accepts
// the viewer's data version. Live pastes strip positions until placement.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Command,
    Clipboard,
}

fn decode_entities(
    target: Target,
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
        for (key, n) in [("x", at.x), ("y", at.y), ("z", at.z)] {
            if target == Target::Command {
                data.remove(key);
            } else {
                data.insert(key.into(), Value::Int(n));
            }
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

#[cfg(test)]
pub(super) fn read(input: impl Read) -> Result<Schematic> {
    read_with(input, |_, _| Err(invalid()))
}

pub(super) fn load(
    input: impl Read,
    source: &mut fabric::server::commands::Context,
) -> Result<Schematic> {
    let (named, root) = read_root(input)?;
    if named && root.contains_key("Materials") {
        return alpha::load(source, root);
    }
    read_sponge(Target::Command, root, |version, clip| {
        upgrade::run(source, version, clip)
    })
}

#[cfg(test)]
fn read_with(
    input: impl Read,
    convert: impl FnOnce(i32, &mut Schematic) -> Result<()>,
) -> Result<Schematic> {
    let (_, root) = read_root(input)?;
    read_sponge(Target::Command, root, convert)
}

fn read_root(input: impl Read) -> Result<(bool, Compound)> {
    let mut bytes = Vec::new();
    GzDecoder::new(input)
        .take(nbt::BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(io_error)?;
    Ok((
        bytes.starts_with(b"\x0a\x00\x09Schematic"),
        nbt::read(&bytes)?,
    ))
}

fn read_sponge(
    target: Target,
    mut root: Compound,
    convert: impl FnOnce(i32, &mut Schematic) -> Result<()>,
) -> Result<Schematic> {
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
    let schema = if version >= 2 {
        integer(&s, "DataVersion")?
    } else {
        // SpongeSchematicV1Reader uses 1.13.2 for its unversioned palette and tiles.
        upgrade::MC_1_13_2
    };
    if target == Target::Command && schema > DATA_VERSION {
        return Err(Error::message(
            "Schematic data is newer than this Minecraft version.",
        ));
    }
    let (region, origin) = extent(&s, version)?;
    let len = region.checked_len()?;
    let biomes = decode_biomes(&mut s, version, region)?.map(Arc::new);
    let occupants = if version >= 2 {
        occupants::decode(s.remove("Entities"), (version == 3).then_some(region.min()))?
    } else {
        Vec::new()
    };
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
    let entities = decode_entities(target, tags, region, version)?;
    let mut clip = Schematic {
        occupants,
        biomes,
        region,
        origin,
        palette,
        cells,
        entities,
    };
    // The stream adapter selects its own fixer for an older schema.
    if target == Target::Clipboard || (0..DATA_VERSION).contains(&schema) {
        // Validate the complete input before invoking the platform. On
        // failure drop the temporary clipboard, including upgraded pages.
        convert(schema, &mut clip)?;
    }
    Ok(clip)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn version_two_biome_columns_expand_through_y_and_validate_the_palette() {
        let region = CuboidRegion::new(Point::new(12, 4, -3), Point::new(14, 6, -2));
        let mut raw = Compound::from([
            (
                "BiomePalette".into(),
                Value::Compound(Compound::from([
                    ("minecraft:plains".into(), Value::Int(0)),
                    ("data:custom".into(), Value::Int(1)),
                ])),
            ),
            ("BiomePaletteMax".into(), Value::Int(2)),
            (
                "BiomeData".into(),
                Value::ByteArray(ByteArray::new(vec![1, 1, 0, 1, 0, 0])),
            ),
        ]);
        let biome = decode_biomes(&mut raw.clone(), 2, region).unwrap().unwrap();
        assert_eq!(biome.cells, [1, 1, 0, 1, 0, 0].repeat(3));
        assert_eq!(biome.palette[1].key(), "data:custom");
        assert!(
            decode_biomes(&mut raw.clone(), 1, region)
                .unwrap()
                .is_none()
        );
        raw.insert("BiomePaletteMax".into(), Value::Int(1));
        assert!(decode_biomes(&mut raw, 2, region).is_err());
    }

    #[test]
    fn malformed_version_three_biome_containers_fail_before_paste() {
        let region = CuboidRegion::new(Point::ZERO, Point::new(2, 0, 0));
        let decode = |key: &str, cells: Vec<i8>| {
            let tags = Compound::from([
                (
                    "Palette".into(),
                    Value::Compound(Compound::from([(key.into(), Value::Int(0))])),
                ),
                ("Data".into(), Value::ByteArray(ByteArray::new(cells))),
            ]);
            decode_biomes(
                &mut Compound::from([("Biomes".into(), Value::Compound(tags))]),
                3,
                region,
            )
        };
        assert!(decode("bad\nkey", vec![0; 3]).is_err());
        assert!(decode("minecraft:plains", vec![0; 2]).is_err());
        assert!(decode("minecraft:plains", vec![0, 1, 0]).is_err());
        assert!(decode("minecraft:plains", vec![0; 3]).is_ok());
    }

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
