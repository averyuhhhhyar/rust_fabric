// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! A detached ClipboardReader or ClipboardWriter has no command source.
//! Exchange one bounded palette image without retaining a JVM object.
//! Coordinates are min, max, origin. State and optional biome palettes each
//! precede XZY u16 slots. Sparse block tags and detached entities follow.
use super::{
    Biome, BiomeVolume, Compound, CuboidRegion, PALETTE_LIMIT, Point, Result, Schematic, Sponge,
    Target, Value, alpha, extent, integer, invalid, nbt, read_sponge, upgrade, v2, write_root,
};
use crate::{
    Error,
    extent::{
        entities::session,
        transfer::{self, Reader},
    },
};
use fabric::java::{JByteArray, JObject, Java};
use std::sync::Arc;

const CELL_LIMIT: usize = 1 << 20;
const NAME_LIMIT: usize = 4 << 20;
const LIMIT: usize = 32 << 20;

fn volume(region: CuboidRegion) -> Result<usize> {
    let last = v2::difference(region.max(), region.min())?;
    if [last.x, last.y, last.z]
        .into_iter()
        .any(|n| n >= i32::from(u16::MAX))
    {
        return Err(invalid());
    }
    let n = region.checked_len()?;
    if n > CELL_LIMIT {
        return Err(invalid());
    }
    Ok(n)
}

fn append<'a>(
    out: &mut Vec<u8>,
    names: impl ExactSizeIterator<Item = &'a str>,
    cells: &[u32],
    n: usize,
) -> Result<()> {
    let count = names.len();
    if !(1..=PALETTE_LIMIT).contains(&count) || cells.len() != n {
        return Err(invalid());
    }
    out.extend_from_slice(&(count as i32).to_be_bytes());
    let mut left = NAME_LIMIT;
    for name in names {
        let len = u16::try_from(name.len()).map_err(|_| invalid())?;
        if len == 0 || name.contains('\0') {
            return Err(invalid());
        }
        left = left.checked_sub(name.len()).ok_or_else(invalid)?;
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(name.as_bytes());
    }
    for &id in cells {
        if id as usize >= count {
            return Err(invalid());
        }
        out.extend_from_slice(&(id as u16).to_be_bytes());
    }
    Ok(())
}

fn pack(clip: &Schematic) -> Result<Vec<u8>> {
    let count = volume(clip.region)?;
    let mut out = Vec::with_capacity(44 + count * 2);
    for point in [clip.region.min(), clip.region.max(), clip.origin] {
        for value in [point.x, point.y, point.z] {
            out.extend_from_slice(&value.to_be_bytes());
        }
    }
    append(
        &mut out,
        clip.palette.iter().map(String::as_str),
        &clip.cells,
        count,
    )?;
    if let Some(volume) = &clip.biomes {
        append(
            &mut out,
            volume.palette.iter().map(Biome::key),
            &volume.cells,
            count,
        )?;
    } else {
        out.extend_from_slice(&0_i32.to_be_bytes());
    }
    let sparse = transfer::encode(&clip.entities, count)?;
    out.extend_from_slice(&(sparse.len() as i32).to_be_bytes());
    out.extend_from_slice(&sparse);
    session::append(&clip.occupants, &mut out).ok_or_else(invalid)?;
    Ok(out)
}

fn palette<T>(
    src: &mut Reader<'_>,
    n: usize,
    read: impl Fn(&str) -> Option<T>,
) -> Result<(Vec<T>, Vec<u32>)> {
    let size = src.int()? as usize;
    if size > PALETTE_LIMIT {
        return Err(invalid());
    }
    let mut names = Vec::with_capacity(size);
    let mut left = NAME_LIMIT;
    for _ in 0..size {
        let len = usize::from(src.slot()?);
        left = left.checked_sub(len).ok_or_else(invalid)?;
        let key = std::str::from_utf8(src.take(len)?).map_err(|_| invalid())?;
        if key.is_empty() || key.contains('\0') {
            return Err(invalid());
        }
        names.push(read(key).ok_or_else(invalid)?);
    }
    let mut cells = Vec::new();
    if size > 0 {
        let bytes = src.take(n * 2)?;
        cells.reserve(n);
        for &word in bytes.as_chunks::<2>().0 {
            let slot = u16::from_be_bytes(word);
            if usize::from(slot) >= size {
                return Err(invalid());
            }
            cells.push(u32::from(slot));
        }
    }
    Ok((names, cells))
}

fn unpack(bytes: &[u8]) -> Result<Schematic> {
    let mut input = Reader::new(bytes, invalid);
    let mut point =
        || -> Result<Point> { Ok(Point::new(input.int()?, input.int()?, input.int()?)) };
    let first = point()?;
    let region = CuboidRegion::new(first, point()?);
    let origin = point()?;
    if region.min() != first {
        return Err(invalid());
    }
    let n = volume(region)?;
    let (palette, cells) = palette(&mut input, n, |s| Some(s.to_owned()))?;
    if palette.is_empty() {
        return Err(invalid());
    }
    let (keys, slots) = self::palette(&mut input, n, Biome::from_key)?;
    let biomes = (!keys.is_empty()).then(|| {
        Arc::new(BiomeVolume {
            palette: keys,
            cells: slots,
        })
    });
    let len = input.int()? as usize;
    let entities = transfer::tags(input.take(len)?, n)?;
    let occupants = session::read(input.remaining()).ok_or_else(invalid)?;
    Ok(Schematic {
        region,
        origin,
        palette,
        cells,
        biomes,
        entities,
        occupants,
    })
}

fn encode(bytes: &[u8], format: i32, version: i32) -> Result<Vec<u8>> {
    let kind = match format {
        2 => Sponge::V2,
        3 => Sponge::V3,
        _ => return Err(invalid()),
    };
    let clip = unpack(bytes)?;
    if kind == Sponge::V3 {
        v2::difference(clip.region.min(), clip.origin)?;
    }
    let mut data = vec![];
    write_root(&clip, kind, version, &mut data)?;
    nbt::validate(&data)?;
    Ok(data)
}

// Data fixers and numeric palette lookups are paged callbacks. Each page
// releases its local references before proceeding to the next one.
fn scoped<T>(java: &mut Java, run: impl FnOnce(&mut Java) -> fabric::Result<T>) -> Result<T> {
    let owner = java.bridge;
    Ok(java.env.with_local_frame(16, |env| {
        let bridge = env.new_local_ref(owner)?;
        run(&mut Java {
            env,
            bridge: &bridge,
        })
    })?)
}

fn decode(java: &mut Java, bytes: &[u8], format: i32, fixer: &JObject) -> Result<Vec<u8>> {
    let tags: Compound = nbt::read(bytes)?;
    if format == 0 {
        volume(alpha::bounds(&tags)?.0)?;
        let mut clip = alpha::read(tags, |pairs| scoped(java, |j| alpha::names(j, pairs)))?;
        if !fixer.is_null() {
            upgrade::alpha_using(&mut clip, |version, kind, page| {
                scoped(java, |j| upgrade::invoke(j, version, kind, page, fixer))
            })?;
        }
        return pack(&clip);
    }
    let body = match tags.get("Schematic") {
        Some(Value::Compound(body)) if format == 3 => body,
        None if matches!(format, 1 | 2) => &tags,
        _ => return Err(invalid()),
    };
    if integer(body, "Version")? != format {
        return Err(invalid());
    }
    volume(extent(body, format)?.0)?;
    let clip = read_sponge(Target::Clipboard, tags, |version, clip| {
        if fixer.is_null() {
            return Ok(());
        }
        upgrade::convert_for(Target::Clipboard, clip, |kind, page| {
            scoped(java, |j| upgrade::invoke(j, version, kind, page, fixer))
        })
    })?;
    pack(&clip)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.SchematicStreams")]
fn convert<'a>(
    java: &mut Java<'_, 'a>,
    input: JObject<'a>,
    format: i32,
    version: i32,
    write: bool,
    fixer: JObject<'a>,
) -> fabric::Result<JObject<'a>> {
    let input = java.env.cast_local::<JByteArray>(input)?;
    let result = if input.len(java.env)? <= LIMIT {
        let bytes = java.env.convert_byte_array(&input)?;
        if write {
            encode(&bytes, format, version)
        } else {
            decode(java, &bytes, format, &fixer)
        }
    } else {
        Err(invalid())
    };
    let data = match result {
        Ok(data) if data.len() <= LIMIT => data,
        Err(Error::Game(error)) => return Err(error),
        _ => Vec::new(),
    };
    Ok(java.env.byte_array_from_slice(&data)?.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn clip() -> Schematic {
        Schematic {
            region: CuboidRegion::new(Point::new(-5, 4, 1), Point::new(-4, 5, 2)),
            origin: Point::new(-3, 0, 2),
            palette: vec!["minecraft:air".into(), "minecraft:stone".into()],
            cells: vec![1, 0, 0, 1, 0, 0, 1, 1],
            biomes: Some(Arc::new(BiomeVolume {
                palette: vec![Biome::from_key("minecraft:plains").unwrap()],
                cells: vec![0; 8],
            })),
            entities: Default::default(),
            occupants: vec![],
        }
    }

    #[test]
    fn detached_frames_share_both_sponge_encoders() {
        let clip = clip();
        let data = pack(&clip).unwrap();
        assert_eq!(pack(&unpack(&data).unwrap()).unwrap(), data);
        for version in [2, 3] {
            let bytes = encode(&data, version, super::super::DATA_VERSION).unwrap();
            let copy = read_sponge(Target::Command, nbt::read(&bytes).unwrap(), |_, _| {
                panic!("current version")
            })
            .unwrap();
            assert_eq!(pack(&copy).unwrap(), data);
        }
    }

    #[test]
    fn detached_tiles_keep_positions_and_the_viewers_version_policy() {
        let mut clip = clip();
        let tag = Compound::from([
            ("id".into(), Value::String("minecraft:chest".into())),
            ("x".into(), Value::Int(999)),
        ]);
        clip.entities
            .insert(5, fastnbt::to_bytes(&tag).unwrap().into());
        let expected = clip.region.point_at(5);
        let data = pack(&clip).unwrap();
        for version in [2, 3] {
            let schema = super::super::DATA_VERSION + 1;
            let bytes = encode(&data, version, schema).unwrap();
            let tags: Compound = nbt::read(&bytes).unwrap();
            assert!(
                read_sponge(Target::Command, tags.clone(), |_, _| panic!(
                    "future version"
                ))
                .is_err()
            );
            let copy = read_sponge(Target::Clipboard, tags, |v, _| {
                assert_eq!(v, schema);
                Ok(())
            })
            .unwrap();
            let raw: Compound = nbt::read(&copy.entities[&5]).unwrap();
            assert_eq!(raw["x"], Value::Int(expected.x));
            assert_eq!(raw["y"], Value::Int(expected.y));
            assert_eq!(raw["z"], Value::Int(expected.z));
        }
    }

    #[test]
    fn invalid_rows_are_rejected_before_returning_a_clipboard() {
        let mut bytes = pack(&clip()).unwrap();
        for end in 0..bytes.len() {
            assert!(unpack(&bytes[..end]).is_err());
        }
        bytes.push(0);
        assert!(unpack(&bytes).is_err());
        bytes.pop();
        assert!(encode(&bytes, 1, 0).is_err());
        bytes[36..40].copy_from_slice(&65537_i32.to_be_bytes());
        assert!(unpack(&bytes).is_err());
        let mut bad = clip();
        bad.cells[1] = 2;
        assert!(pack(&bad).is_err());
        bad.region.pos2 = Point::new(i32::MAX, 4, 1);
        assert!(pack(&bad).is_err());
        bad.region = CuboidRegion::new(Point::ZERO, Point::new(1023, 1023, 1));
        assert!(volume(bad.region).is_err());
    }
}
