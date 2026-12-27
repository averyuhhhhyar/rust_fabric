// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Generate a detached volume, then apply the selected cells through
//! the same ordered edit and history paths as other region commands.
mod noise;

use super::{Arguments, Call, Error, Point, Result, StateId, arguments::number_error};
use crate::{
    extent::{biomes::BiomeVolume, clipboard::BlockArrayClipboard},
    regions::{CuboidRegion, Selection},
};
use fabric::{
    java::{JObject, Java},
    server::{biomes::Biome, commands::Context},
};

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.FlatTerrain",
    name = "column",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;I[I)Ljava/lang/String;"
)]
fn column(
    java: &mut Java,
    level: &JObject<'_>,
    first: i32,
    output: &JObject<'_>,
) -> fabric::Result<String> {
}

const CELLS: usize = 65_536;

fn bounds(region: CuboidRegion) -> Result<usize> {
    let (lo, hi) = (region.min(), region.max());
    // Validate the raw coordinates before computing i32 sizes or allocating.
    if lo.x < -30_000_000
        || lo.z < -30_000_000
        || hi.x >= 30_000_000
        || hi.z >= 30_000_000
        || i64::from(hi.y) - i64::from(lo.y) >= 4096
    {
        return Err(Error::message("Invalid regeneration bounds."));
    }
    let count = region.checked_len()?;
    if count > CELLS {
        return Err(Error::message("Regeneration is limited to 65536 blocks."));
    }
    Ok(count)
}

fn expand(rows: &[i32], count: usize) -> Result<Vec<StateId>> {
    if rows.is_empty() || count == 0 || count > CELLS || !count.is_multiple_of(rows.len()) {
        return Err(Error::message("Invalid terrain dimensions."));
    }
    let plane = count / rows.len();
    let mut states = Vec::with_capacity(count);
    for &raw in rows {
        let state =
            StateId::from_raw(raw).ok_or_else(|| Error::message("Invalid terrain state."))?;
        states.extend(std::iter::repeat_n(state, plane));
    }
    Ok(states)
}

fn capture(
    source: &mut Context,
    selection: Selection,
    origin: Point,
    biomes: bool,
) -> Result<BlockArrayClipboard> {
    let region = selection.bounds;
    let count = bounds(region)?;
    let mut rows = vec![0; region.size().y as usize];
    let key = source.with_level_java(|java, level| {
        let output = java.env.new_int_array(rows.len())?;
        let key = column(java, level, region.min().y, &output)?;
        if !key.is_empty() {
            output.get_region(java.env, 0, &mut rows)?;
        }
        Ok(key)
    })?;
    let noise::Terrain {
        mut states,
        biomes: mut data,
        mut entities,
    } = if key.is_empty() {
        noise::capture(source, region, count, biomes)?
    } else {
        let biome =
            Biome::from_key(&key).ok_or_else(|| Error::message("Invalid generated biome."))?;
        noise::Terrain {
            states: expand(&rows, count)?,
            biomes: biomes.then(|| BiomeVolume {
                palette: vec![biome],
                cells: vec![0; count],
            }),
            entities: Default::default(),
        }
    };
    if !selection.is_cuboid() {
        let air = source
            .block_state("minecraft:air")?
            .ok_or_else(|| Error::message("Missing air state."))?;
        let skipped = region
            .points()
            .enumerate()
            .filter(|(_, p)| !selection.contains(*p))
            .map(|(index, _)| {
                states[index] = air;
                entities.remove(&index);
                index
            });
        if let Some(data) = &mut data {
            data.clear(skipped);
        } else {
            skipped.for_each(drop);
        }
    }
    Ok(BlockArrayClipboard {
        selection,
        origin,
        states,
        biomes: data.map(Into::into),
        entities,
        occupants: Vec::new(),
        stored: Vec::new(),
    })
}
pub(super) fn run(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let seed = args
        .next()
        .map(|value| {
            crate::util::numbers::long(value)
                .ok_or_else(|| Error::bad_value("[seed]", number_error(value), "any long"))
        })
        .transpose()?;
    args.finish()?;
    let selection = call.selection()?;
    let to_clipboard = args.flag('c');
    let origin = if to_clipboard {
        call.origin()?
    } else {
        selection.bounds.min()
    };
    // The game no longer supports overriding WorldGenSettings here.
    if seed.is_some() {
        return super::feedback::exception(
            call.source,
            "UnsupportedOperationException",
            "26.1+ worldgen does not support overriding the seed for regen",
        );
    }
    let data = capture(call.source, selection, origin, args.flag('b'))?;
    if to_clipboard {
        call.state.clipboard = Some(data.into());
    } else {
        call.edit(|edit| {
            // CoreMcWorld.regenForWorld submits the biome immediately
            // after each block. A change limit flushes the accepted block
            // prefix, so also commit its biome rows before reporting it.
            let bounds = data.selection.bounds;
            let mut end = data.states.len();
            let mut result = Ok(());
            for (index, point) in bounds.points().enumerate() {
                if !data.selection.contains(point) {
                    continue;
                }
                match edit.set_full(point, data.states[index], None, data.entities.get(&index)) {
                    Ok(()) => {}
                    Err(error @ Error::ChangeLimit(_)) => {
                        end = index;
                        result = Err(error);
                        break;
                    }
                    Err(error) => return Err(error),
                }
            }
            if end != 0
                && let Some(biomes) = &data.biomes
            {
                edit.paste_biomes(
                    bounds
                        .points()
                        .zip(biomes.iter())
                        .take(end)
                        .filter(|(p, _)| data.selection.contains(*p)),
                )?;
            }
            result
        })?;
    }
    call.info("Region regenerated.")
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_before_multiplying_or_allocating() {
        let p = Point::new;
        let start = p(-16, -64, -16);
        let check = |x, y, z| bounds(CuboidRegion::new(start, p(x, y, z)));
        assert_eq!(check(47, -49, 47).unwrap(), CELLS);
        assert!(check(48, -49, 47).is_err());
        assert!(check(i32::MIN, 0, 0).is_err());
        assert!(check(0, 0, i32::MAX).is_err());
        assert!(check(0, i32::MAX, 0).is_err());
        assert_eq!(check(-16, 4031, -16).unwrap(), 4096);
        assert!(check(-16, 4032, -16).is_err());
    }

    #[test]
    fn repeat_each_layer_in_xzy_order() {
        let rows = [19, 7, 7, 2, 0];
        let states = expand(&rows, 30).unwrap();
        let (planes, remainder) = states.as_chunks::<6>();
        assert!(remainder.is_empty());
        assert_eq!(planes.len(), rows.len());
        for (plane, raw) in planes.iter().zip(rows) {
            assert!(
                plane
                    .iter()
                    .all(|&state| Some(state) == StateId::from_raw(raw))
            );
        }
        for (bad, count) in [
            (&[][..], 1),
            (&[1], 0),
            (&[1, 2], 3),
            (&[-1], 1),
            (&[1], CELLS + 1),
        ] {
            assert!(expand(bad, count).is_err());
        }
    }

    #[test]
    fn seed_is_a_java_long_even_when_overriding_unsupported() {
        use crate::util::numbers::long;
        assert_eq!(long("-９223372036854775808"), Some(i64::MIN));
        assert_eq!(long("9223372036854775808"), None);
        assert_eq!(long("+１９"), Some(19));
    }
}
