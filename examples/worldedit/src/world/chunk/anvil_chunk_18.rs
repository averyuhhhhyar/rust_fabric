// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! AnvilChunk18 and PackedIntArrayReader. A section stays uniform or is
//! decoded once, in X/Z/Y order. No game calls occur during cell lookup.
use crate::{
    Error, Result, math::BlockVector3 as Point, world::snapshot::experimental::fs::Snapshot,
};
use fabric::server::blocks::{MAX_ENTITY_BYTES, StateId};
use fastnbt::{LongArray, Value};
use serde::Deserialize;
use std::{collections::HashMap, sync::Arc};

const CELLS: usize = 4096;
pub(crate) type Compound = HashMap<String, Value>;

#[derive(Deserialize)]
struct ChunkTag {
    #[serde(rename = "xPos")]
    x: i32,
    #[serde(rename = "zPos")]
    z: i32,
    sections: Vec<SectionTag>,
    #[serde(default)]
    block_entities: Vec<Compound>,
}

#[derive(Deserialize)]
struct SectionTag {
    #[serde(rename = "Y")]
    y: i32,
    block_states: Option<StatesTag>,
}

#[derive(Deserialize)]
struct StatesTag {
    palette: Vec<Value>,
    data: Option<LongArray>,
}

pub(crate) struct Chunk {
    sections: HashMap<i32, Box<[StateId]>>,
    entities: HashMap<Point, Arc<[u8]>>,
}

fn invalid(reason: &str) -> Error {
    Error::message(format!("Invalid snapshot data: {reason}"))
}

fn integer(entry: &Compound, key: &str) -> Result<i32> {
    match entry.get(key) {
        Some(Value::Int(n)) => Ok(*n),
        _ => Err(invalid("missing block entity coordinate")),
    }
}

fn palette_entry(value: Value) -> Result<(String, Compound)> {
    // A heterogeneous list stores primitive elements under the empty key.
    let value = match value {
        Value::Compound(mut object) if object.len() == 1 && object.contains_key("") => {
            object.remove("").expect("present")
        }
        other => other,
    };
    match value {
        Value::String(key) => Ok((key, Compound::new())),
        Value::Compound(mut state) => {
            let Some(Value::String(name)) = state.remove("id").or_else(|| state.remove("Name"))
            else {
                return Err(invalid("missing block type"));
            };
            let properties = match state
                .remove("properties")
                .or_else(|| state.remove("Properties"))
            {
                Some(Value::Compound(properties)) => properties,
                None => Compound::new(),
                _ => return Err(invalid("invalid block properties")),
            };
            Ok((name, properties))
        }
        _ => Err(invalid("expected block ID or block state compound")),
    }
}

fn unpack(palette: &[StateId], data: &[i64]) -> Result<Box<[StateId]>> {
    // Mojang pads each word. Indices never straddle a 64-bit boundary.
    // The disk codec only stores palette and data. Even global palettes
    // are remapped to local indices by PalettedContainer.pack on save.
    // Word count alone is ambiguous: both 11-bit and 12-bit values
    // occupy five slots per word. Block palettes use at least four bits.
    if !(2..=CELLS).contains(&palette.len()) {
        return Err(invalid("invalid packed block palette"));
    }
    let width = ((palette.len() - 1).ilog2() + 1).max(4) as usize;
    let per = 64 / width;
    if data.len() != CELLS.div_ceil(per) {
        return Err(invalid("invalid packed block count"));
    }
    let mask = (1_u64 << width) - 1;
    let mut output = Vec::with_capacity(CELLS);
    for &word in data {
        let mut bits = word as u64;
        for _ in 0..per.min(CELLS - output.len()) {
            let index = (bits & mask) as usize;
            let state = palette.get(index).ok_or_else(|| {
                Error::message(format!("Invalid block state table entry: {index}"))
            })?;
            output.push(*state);
            bits >>= width;
        }
    }
    Ok(output.into_boxed_slice())
}

impl Chunk {
    pub(crate) fn read(
        snapshot: &mut Snapshot,
        x: i32,
        z: i32,
        resolve: impl FnMut(&str, &Compound) -> Result<StateId>,
    ) -> Result<Option<Self>> {
        let Some(bytes) = snapshot
            .chunk_nbt(x, z)
            .map_err(|err| Error::message(err.to_string()))?
        else {
            return Ok(None);
        };
        // chunk_nbt already checked length, framing, nesting and list counts.
        Self::decode(&bytes, x, z, resolve).map(Some)
    }

    fn decode(
        bytes: &[u8],
        x: i32,
        z: i32,
        mut resolve: impl FnMut(&str, &Compound) -> Result<StateId>,
    ) -> Result<Self> {
        let tag: ChunkTag =
            fastnbt::from_bytes(bytes).map_err(|_| invalid("unreadable section data"))?;
        if (tag.x, tag.z) != (x, z) || tag.sections.len() > 1024 {
            return Err(invalid("chunk coordinates or dimensions"));
        }
        let mut sections = HashMap::with_capacity(tag.sections.len());
        for section in tag.sections {
            let Some(states) = section.block_states else {
                continue;
            };
            if states.palette.is_empty() {
                continue;
            }
            if states.palette.len() > CELLS {
                return Err(invalid("oversized block palette"));
            }
            let mut palette = Vec::with_capacity(states.palette.len());
            for (index, item) in states.palette.into_iter().enumerate() {
                let (name, properties) = palette_entry(item)?;
                let state = resolve(&name, &properties).map_err(|error| {
                    if matches!(error, Error::Game(_)) {
                        return error;
                    }
                    let y = section.y;
                    Error::message(format!(
                        "Invalid block palette entry in section {y} at index {index}: Invalid block type: {name}"
                    ))
                })?;
                palette.push(state);
            }
            let data = if palette.len() == 1 {
                palette.into_boxed_slice()
            } else {
                unpack(
                    &palette,
                    states
                        .data
                        .as_deref()
                        .ok_or_else(|| invalid("missing sample data"))?,
                )?
            };
            sections.insert(section.y, data);
        }
        let mut entities = HashMap::new();
        for entity in tag.block_entities {
            let point = Point::new(
                integer(&entity, "x")?,
                integer(&entity, "y")?,
                integer(&entity, "z")?,
            );
            if (point.x >> 4, point.z >> 4) != (x, z) {
                continue;
            }
            let bytes =
                fastnbt::to_bytes(&entity).map_err(|_| invalid("malformed block entity"))?;
            if bytes.len() + 8 > MAX_ENTITY_BYTES {
                return Err(invalid("oversized block entity"));
            }
            entities.insert(point, Arc::from(bytes));
        }
        Ok(Self { sections, entities })
    }

    pub(crate) fn at(&self, p: Point, air: StateId) -> (StateId, Option<&Arc<[u8]>>) {
        let Some(data) = self.sections.get(&(p.y >> 4)) else {
            return (air, None);
        };
        let index = if data.len() == 1 {
            0
        } else {
            ((p.y & 15) << 8) | ((p.z & 15) << 4) | (p.x & 15)
        };
        (data[index as usize], self.entities.get(&p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state(raw: i32) -> StateId {
        StateId::from_raw(raw).unwrap()
    }
    #[test]
    fn packed_nibbles_odd_width_padding_and_bad_indices() {
        for width in 4..=12 {
            let per = 64 / width;
            let palette = (0..(1 << (width - 1)) + 1).map(state).collect::<Vec<_>>();
            let mut data = vec![0_i64; CELLS.div_ceil(per)];
            for i in 0..CELLS {
                data[i / per] |= ((i % palette.len()) as i64) << ((i % per) * width);
            }
            let values = unpack(&palette, &data).unwrap();
            assert_eq!(values.len(), CELLS);
            assert!(
                values
                    .iter()
                    .enumerate()
                    .all(|(i, s)| *s == palette[i % palette.len()])
            );
            data[0] = -1;
            assert!(unpack(&palette, &data).is_err());
        }
        for length in [0, 1, 255, 257, 4096] {
            assert!(unpack(&[state(0), state(1)], &vec![0; length]).is_err());
        }
    }
    #[test]
    fn five_entries_per_word_recover_the_high_bit_at_both_palette_widths() {
        // Both sections are exactly 820 words. Include a high index after
        // the first entry in each word and exercise the final partial word.
        for (width, entries) in [(11, 2048), (12, 2049)] {
            let palette = (0..entries).map(state).collect::<Vec<_>>();
            let indices = [1, entries - 1, 777, 29, 1024];
            let mut data = [0i64; 820];
            for i in 0..CELLS {
                data[i / 5] |= i64::from(indices[i % 5]) << ((i % 5) * width);
            }
            let values = unpack(&palette, &data).unwrap();
            assert_eq!(values.len(), CELLS);
            for (i, value) in values.iter().enumerate() {
                assert_eq!(*value, state(indices[i % 5]), "width {width} cell {i}");
            }
        }
    }

    #[test]
    fn negative_chunk_uniform_mixed_entries_and_nbt() {
        use fastnbt::nbt;
        let bytes=fastnbt::to_bytes(&nbt!({
            "xPos":-1,"zPos":1,
            "sections":[
                {"Y":-1i8,"block_states":{"palette":[{"":"minecraft:chest"}]}},
                {"Y":0,"block_states":{"palette":[{"id":"minecraft:oak_log","properties":{"axis":"x"}}]}},
                {"Y":1,"block_states":{"palette":[{"Name":"minecraft:oak_log","Properties":{"axis":"x"}}]}}
            ],
            "block_entities":[{"id":"minecraft:chest","x":-15,"y":-1,"z":23,"data":1}]
        })).unwrap();
        let chunk = Chunk::decode(&bytes, -1, 1, |name, attrs| match name {
            "minecraft:chest" => Ok(state(10)),
            "minecraft:oak_log" if attrs.get("axis") == Some(&Value::String("x".into())) => {
                Ok(state(11))
            }
            _ => panic!("unknown state"),
        })
        .unwrap();
        let (block, entity) = chunk.at(Point::new(-15, -1, 23), state(0));
        assert_eq!(block, state(10));
        let tag: Compound = fastnbt::from_bytes(entity.unwrap()).unwrap();
        assert_eq!(tag["data"], Value::Int(1));
        for (y, want) in [(-17, 0), (-16, 10), (0, 11), (16, 11), (32, 0)] {
            assert_eq!(chunk.at(Point::new(-1, y, 31), state(0)).0, state(want));
        }
        assert!(Chunk::decode(&bytes, 0, 1, |_, _| panic!("wrong location")).is_err());
    }

    #[test]
    #[ignore = "Set WORLDEDIT_STOCK_SCHEMATICS to a directory containing the flat 26.4.1 chunk_0_0.nbt"]
    fn vanilla_flat_chunk() {
        let root =
            std::path::PathBuf::from(std::env::var_os("WORLDEDIT_STOCK_SCHEMATICS").unwrap());
        let bytes = std::fs::read(root.join("chunk_0_0.nbt")).unwrap();
        let chunk = Chunk::decode(&bytes, 0, 0, |id, _| {
            Ok(state(match id {
                "minecraft:bedrock" => 1,
                "minecraft:dirt" => 2,
                "minecraft:grass_block" => 3,
                "minecraft:air" => 0,
                _ => 4,
            }))
        })
        .unwrap();
        for (y, id) in [(-64, 1), (-63, 2), (-62, 2), (-61, 3), (-60, 0)] {
            assert_eq!(chunk.at(Point::new(0, y, 0), state(0)).0, state(id));
        }
    }
}
