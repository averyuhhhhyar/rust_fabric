// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Decode a complete detached FEATURES snapshot before opening the edit.
//! The game supplies block states, optional biome palette indices, and
//! sparse block-entity NBT from the exact same generated chunk.
use super::{Biome, BiomeVolume, Context, CuboidRegion, Error, JObject, Java, Result, StateId};
use crate::extent::schematic::nbt;
use fabric::java::JByteArray;
use std::{collections::BTreeMap, sync::Arc};

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.generation.NoiseTerrain",
    name = "generate",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;[IZ)[B"
)]
fn generate<'a>(
    java: &mut Java<'_, 'a>,
    level: &JObject<'a>,
    bounds: &JObject<'a>,
    biomes: bool,
) -> fabric::Result<JObject<'a>> {
}

#[derive(Default)]
pub(super) struct Terrain {
    pub states: Vec<StateId>,
    pub biomes: Option<BiomeVolume>,
    pub entities: BTreeMap<usize, Arc<[u8]>>,
}

pub(super) fn capture(
    source: &mut Context,
    region: CuboidRegion,
    count: usize,
    biomes: bool,
) -> Result<Terrain> {
    let (lo, size) = (region.min(), region.size());
    let data = source.with_level_java(|java, level| {
        let bounds = java.env.new_int_array(6)?;
        bounds.set_region(java.env, 0, &[lo.x, lo.y, lo.z, size.x, size.y, size.z])?;
        let result = generate(java, level, &bounds, biomes)?;
        let array = java.env.cast_local::<JByteArray>(result)?;
        java.env.convert_byte_array(&array)
    })?;
    decode(&data, count, biomes)
}

fn invalid() -> Error {
    Error::message("Invalid generated terrain.")
}
fn failure(code: u8) -> Error {
    Error::message(match code {
        1 => "Cannot regenerate an inactive world.",
        // Preserve the original flat generator's refusal for unsupported
        // layers, structures, features and block entities.
        2 => {
            "Regeneration requires an undecorated flat world without structures or block entities."
        }
        3 => {
            "Noise terrain regeneration requires one in-world chunk and at most 512 levels of world height."
        }
        4 => "Another regeneration is still finishing.",
        5 => "Regeneration timed out or the server is stopping.",
        6 => "Regeneration requires an unsupported feature or failed. See the server log.",
        _ => return invalid(),
    })
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        self.0.split_off(..n).ok_or_else(invalid)
    }
    fn int(&mut self) -> Result<i32> {
        Ok(i32::from_be_bytes(
            self.take(4)?.try_into().map_err(|_| invalid())?,
        ))
    }
    fn slot(&mut self) -> Result<u16> {
        Ok(u16::from_be_bytes(
            self.take(2)?.try_into().map_err(|_| invalid())?,
        ))
    }
}
fn decode(payload: &[u8], count: usize, biomes: bool) -> Result<Terrain> {
    if let [code] = payload {
        return Err(failure(*code));
    }
    let mut input = Reader(payload);
    if !(1..=super::CELLS).contains(&count) || input.int()? != count as i32 {
        return Err(invalid());
    }
    let mut states = Vec::with_capacity(count);
    let mut cells = if biomes {
        Vec::with_capacity(count)
    } else {
        Vec::new()
    };
    for _ in 0..count {
        states.push(StateId::from_raw(input.int()?).ok_or_else(invalid)?);
        if biomes {
            cells.push(u32::from(input.slot()?));
        }
    }
    let entries = usize::from(input.slot()?);
    if entries > 256
        || biomes != (entries != 0)
        || cells.iter().any(|&slot| slot as usize >= entries)
    {
        return Err(invalid());
    }
    let mut palette = Vec::with_capacity(entries);
    for _ in 0..entries {
        let length = usize::from(input.slot()?);
        if !(1..=512).contains(&length) {
            return Err(invalid());
        }
        // Registry resource identifiers use only ASCII, so Java's
        // writeUTF length counts exactly these following bytes.
        let key = std::str::from_utf8(input.take(length)?).map_err(|_| invalid())?;
        palette.push(Biome::from_key(key).ok_or_else(invalid)?);
    }
    let biomes = biomes.then_some(BiomeVolume { palette, cells });
    if input.0.len() > 4 << 20 {
        return Err(invalid());
    }
    let mut entities = BTreeMap::new();
    while !input.0.is_empty() {
        let row = input.int()? as usize;
        let len = input.int()? as usize;
        if row >= count
            || len > 1 << 20
            || entities
                .last_key_value()
                .is_some_and(|(&last, _)| last >= row)
        {
            return Err(invalid());
        }
        let bytes = input.take(len)?;
        nbt::validate(bytes).map_err(|_| invalid())?;
        entities.insert(row, Arc::from(bytes));
    }
    Ok(Terrain {
        states,
        biomes,
        entities,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn volume() -> Vec<u8> {
        let mut b = Vec::from(3_i32.to_be_bytes());
        for (state, slot) in [(4_i32, 0_u16), (7, 1), (8, 0)] {
            b.extend(state.to_be_bytes());
            b.extend(slot.to_be_bytes());
        }
        b.extend(2_u16.to_be_bytes());
        for key in ["minecraft:forest", "minecraft:desert"] {
            b.extend((key.len() as u16).to_be_bytes());
            b.extend(key.as_bytes());
        }
        b
    }
    const NBT: [u8; 4] = [10, 0, 0, 0];
    fn row(out: &mut Vec<u8>, key: i32, data: &[u8]) {
        out.extend(key.to_be_bytes());
        out.extend((data.len() as i32).to_be_bytes());
        out.extend(data);
    }
    #[test]
    fn sparse_tags_and_optional_biomes_have_independent_indices() {
        let mut b = volume();
        row(&mut b, 0, &NBT);
        row(&mut b, 2, &NBT);
        let result = decode(&b, 3, true).unwrap();
        assert_eq!(result.states[1], StateId::from_raw(7).unwrap());
        assert_eq!(result.biomes.unwrap().cells, [0, 1, 0]);
        assert_eq!(&*result.entities[&2], &NBT);
        assert!(!result.entities.contains_key(&1));

        let mut b = Vec::from(1_i32.to_be_bytes());
        b.extend(0_i32.to_be_bytes());
        b.extend(0_u16.to_be_bytes());
        assert!(decode(&b, 1, false).unwrap().biomes.is_none());
        assert!(decode(&b, 1, true).is_err());
    }
    #[test]
    fn refuse_partial_terrain_before_publishing_any_rows() {
        let b = volume();
        for end in 0..b.len() {
            assert!(decode(&b[..end], 3, true).is_err())
        }
        for code in 0..=7 {
            assert!(decode(&[code], 3, true).is_err())
        }
        for count in [0, 2, 4, 65_537, usize::MAX] {
            assert!(decode(&b, count, true).is_err())
        }
        for offset in [4, 8, 22, 24, 26] {
            let mut invalid = b.clone();
            invalid[offset] = 255;
            assert!(decode(&invalid, 3, true).is_err())
        }
        for index in [-1, 0, 1, 3, i32::MAX] {
            let mut invalid = b.clone();
            row(&mut invalid, 1, &NBT);
            row(&mut invalid, index, &NBT);
            assert!(decode(&invalid, 3, true).is_err())
        }
        for bytes in [&[][..], &[10, 0, 0], &[0, 0, 0, 0]] {
            let mut invalid = b.clone();
            row(&mut invalid, 0, bytes);
            assert!(decode(&invalid, 3, true).is_err())
        }
    }
}
