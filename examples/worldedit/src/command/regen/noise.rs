// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Decode a complete detached FEATURES snapshot before opening the edit.
//! The game supplies block states, optional biome palette indices, and
//! sparse block-entity NBT from the same generation pass.
use super::{Biome, BiomeVolume, Context, Error, JObject, Java, Point, Result, Selection, StateId};
use crate::extent::transfer::Reader;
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

// CoreMcWorld submits one FEATURES request per Region.getChunks() entry.
// The server thread waits for each before the next request, so earlier
// decoration can change the neighbors a later request observes.
fn request(
    selection: &Selection,
    order: impl FnOnce(&mut [Point]) -> Result<()>,
) -> Result<Vec<i32>> {
    let region = selection.bounds;
    let (lo, size, hi) = (region.min(), region.size(), region.max());
    let mut message = vec![lo.x, lo.y, lo.z, size.x, size.y, size.z];
    let min_x = lo.x >> 4;
    let min_z = lo.z >> 4;
    let width = (hi.x >> 4) - min_x + 1;
    let depth = (hi.z >> 4) - min_z + 1;
    // Never enumerate a large extent. With no list the generator accepts
    // only a single target and reports its own error for unsupported worlds.
    if width > 8 || depth > 8 || width * depth > 16 || (width == 1 && depth == 1) {
        return Ok(message);
    }
    let mut chunks = super::super::chunks::chunks(selection)?;
    if chunks.is_empty() || chunks.len() > 16 {
        return Err(invalid());
    }
    order(&mut chunks)?;
    let mut covered = 0u16;
    for chunk in chunks {
        let (x, z) = (chunk.y - min_x, chunk.z - min_z);
        if !(0..width).contains(&x) || !(0..depth).contains(&z) {
            return Err(invalid());
        }
        let bit = 1u16 << (width * z + x);
        if covered & bit != 0 {
            return Err(invalid());
        }
        covered |= bit;
        message.extend([chunk.y, chunk.z]);
    }
    // Some non-flat region implementations enumerate only a plane.
    // Never write placeholder cells to selected coordinates, or publish
    // a clipboard with a missing chunk as air.
    if covered.count_ones() as i32 != width * depth
        && selection.points().any(|p| {
            let x = (p.x >> 4) - min_x;
            let z = (p.z >> 4) - min_z;
            covered & (1u16 << (width * z + x)) == 0
        })
    {
        return Err(Error::message(
            "The region's chunk list does not cover the selection.",
        ));
    }
    Ok(message)
}

pub(super) fn capture(
    source: &mut Context,
    selection: &Selection,
    count: usize,
    biomes: bool,
) -> Result<Terrain> {
    let request = request(selection, |points| {
        super::super::region::order::visit(source, points)
    })?;
    let data = source.with_level_java(|java, level| {
        let bounds = java.env.new_int_array(request.len())?;
        bounds.set_region(java.env, 0, &request)?;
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
        2 => "Unsupported terrain generator or flat-world layers.",
        3 => {
            "Terrain generation requires in-world bounds spanning at most 16 chunks with up to 8 per axis and 512 levels of world height."
        }
        4 => "Another regeneration is still finishing.",
        5 => "Regeneration timed out or the server is stopping.",
        6 => "Regeneration requires an unsupported feature or failed. See the server log.",
        _ => return invalid(),
    })
}

fn decode(payload: &[u8], count: usize, biomes: bool) -> Result<Terrain> {
    if let [code] = payload {
        return Err(failure(*code));
    }
    let mut input = Reader::new(payload, invalid);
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
    let entities = input.tag_map(count)?;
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
    fn full_height_tags_and_biomes_remain_global_across_live_transfer_pages() {
        let count = 16 * 384 * 16_usize;
        let mut b = Vec::from((count as i32).to_be_bytes());
        for index in 0..count {
            let slot = (index / 65_536) as u16;
            b.extend((index as i32 % 2).to_be_bytes());
            b.extend(slot.to_be_bytes());
        }
        b.extend(2_u16.to_be_bytes());
        for key in ["minecraft:plains", "minecraft:forest"] {
            b.extend((key.len() as u16).to_be_bytes());
            b.extend(key.as_bytes());
        }
        for i in [65_535, 65_536, 98_303] {
            row(&mut b, i, &NBT);
        }
        let s = decode(&b, count, true).unwrap();
        assert_eq!(
            s.entities.keys().copied().collect::<Vec<_>>(),
            [65_535, 65_536, 98_303]
        );
        assert_eq!(&s.biomes.unwrap().cells[65_535..=65_536], &[0, 1]);
        assert_eq!(s.states[65_535].raw(), 1);
        assert_eq!(s.states[65_536].raw(), 0);
        row(&mut b, count as i32, &NBT);
        assert!(decode(&b, count, true).is_err());
        let over = super::super::CELLS + 1;
        assert!(decode(&(over as i32).to_be_bytes(), over, false).is_err());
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

    fn box_at(x: i32, z: i32, end_x: i32, end_z: i32) -> Selection {
        crate::regions::CuboidRegion::new(Point::new(x, 13, z), Point::new(end_x, 16, end_z)).into()
    }
    #[test]
    fn ordered_targets_keep_signed_coordinates_and_observed_iteration_order() {
        let selection = box_at(-1, -1, 0, 0);
        let data = request(&selection, |items| {
            assert_eq!(items.len(), 4);
            items.reverse();
            Ok(())
        })
        .unwrap();
        assert_eq!(data, [-1, 13, -1, 2, 4, 2, 0, 0, 0, -1, -1, 0, -1, -1]);
        let max = box_at(-32, -32, 31, 31);
        assert_eq!(request(&max, |_| Ok(())).unwrap().len(), 38);
        let one = box_at(-16, -16, -1, -1);
        assert_eq!(
            request(&one, |_| panic!()).unwrap(),
            [-16, 13, -16, 16, 4, 16]
        );
        let over = box_at(-32, -32, 32, 31);
        assert_eq!(request(&over, |_| panic!()).unwrap().len(), 6);
    }

    #[test]
    fn non_square_targets_preserve_coordinate_pairs_across_zero() {
        for width in 1..=9 {
            for depth in 1..=9 {
                let selection = box_at(-48, -32, 16 * width - 49, 16 * depth - 33);
                let count = width * depth;
                let accepted = width <= 8 && depth <= 8 && count <= 16 && count > 1;
                let rows = request(&selection, |items| {
                    assert!(accepted);
                    items.reverse();
                    Ok(())
                })
                .unwrap();
                if !accepted {
                    assert_eq!(rows.len(), 6);
                    continue;
                }
                let expected = (0..width)
                    .rev()
                    .flat_map(|x| (0..depth).rev().flat_map(move |z| [x - 3, z - 2]));
                assert!(rows[6..].iter().copied().eq(expected));
            }
        }
        // A selection crossing both sides of the old grid may still fit.
        let narrow = box_at(15, 31, 112, 31);
        assert_eq!(request(&narrow, |_| Ok(())).unwrap().len(), 22);
        let full = box_at(15, 31, 112, 32);
        assert_eq!(request(&full, |_| Ok(())).unwrap().len(), 38);
        assert!(
            request(&full, |items| {
                items[15] = items[0];
                Ok(())
            })
            .is_err()
        );
        assert!(
            request(&full, |items| {
                items[15].y += 1;
                Ok(())
            })
            .is_err()
        );
        let ninth = box_at(15, 31, 128, 31);
        assert_eq!(request(&ninth, |_| panic!()).unwrap().len(), 6);
        let over = box_at(15, 31, 80, 48);
        assert_eq!(request(&over, |_| panic!()).unwrap().len(), 6);
    }

    #[test]
    fn invalid_target_sets_never_reach_generation() {
        let selection = box_at(31, 31, 32, 32);
        assert!(
            request(&selection, |items| {
                items[0] = items[1];
                Ok(())
            })
            .is_err()
        );
        assert!(
            request(&selection, |items| {
                items[0] = Point::new(0, 3, 2);
                Ok(())
            })
            .is_err()
        );
        assert!(request(&selection, |_| Err(invalid())).is_err());
    }

    #[test]
    fn skip_only_chunks_outside_the_actual_footprint() {
        use crate::regions::{SelectionMode, Selector};
        let mut selector = Selector::default();
        selector.switch(SelectionMode::Polygon { extend: false });
        selector.set(false, Point::new(0, 5, 0)).unwrap();
        selector.set(true, Point::new(31, 5, 0)).unwrap();
        selector.set(true, Point::new(0, 5, 31)).unwrap();
        let triangle = selector.selection().unwrap();
        let data = request(&triangle, |_| Ok(())).unwrap();
        assert_eq!(&data[6..], &[0, 0, 0, 1, 1, 0]);

        // A tetrahedron whose bottom plane fits in one chunk but
        // whose apex occupies another. The Java projection sees only
        // that first chunk. Do not emit a placeholder at the apex.
        selector.switch(SelectionMode::Convex);
        selector.set(false, Point::new(0, 5, 0)).unwrap();
        selector.set(true, Point::new(3, 5, 0)).unwrap();
        selector.set(true, Point::new(0, 5, 3)).unwrap();
        let apex = Point::new(17, 9, 3);
        selector.set(true, apex).unwrap();
        let tetrahedron = selector.selection().unwrap();
        assert!(tetrahedron.points().any(|p| p == apex));
        assert!(request(&tetrahedron, |_| Ok(())).is_err());
    }
}
