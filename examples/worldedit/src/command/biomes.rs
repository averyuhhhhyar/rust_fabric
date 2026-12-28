// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! BiomeCommands. Keep the active registry local
//! to this call. A server or data pack reload can replace any dynamic key.
use super::{
    Arguments, Call,
    feedback::{PRIMARY, rich},
};
use crate::{
    Error, Result, edit_session::biomes::Filter, math::BlockVector3 as Point, regions::CuboidRegion,
};
use fabric::server::biomes::Biome;
use fabric::server::chat::RichSpan;

pub(super) fn lookup<'a>(keys: &'a [Biome], raw: &str) -> Option<&'a Biome> {
    keys.iter()
        .find(|key| key.key() == raw || key.key().strip_prefix("minecraft:") == Some(raw))
}

pub(super) fn resolve<'a>(keys: &'a [Biome], raw: &str) -> Result<&'a Biome> {
    resolve_argument(keys, raw, "<target>")
}
pub(super) fn resolve_argument<'a>(keys: &'a [Biome], raw: &str, arg: &str) -> Result<&'a Biome> {
    lookup(keys, &raw.to_lowercase()).ok_or_else(|| {
        Error::bad_value(
            arg,
            format!("Not a valid biome type: {raw}"),
            "any biome type",
        )
    })
}

fn biome_filter(keys: &[Biome], input: &str) -> Option<Result<Filter>> {
    if input.contains(' ') {
        return None;
    }
    let positive = input.trim_start_matches('!');
    let invert = !(input.len() - positive.len()).is_multiple_of(2);
    let values = positive.strip_prefix('$')?;
    let mut accepted = Vec::new();
    for name in values.split(',') {
        let Some(key) = lookup(keys, name) else {
            return Some(Err(Error::bad_value(
                "<from>",
                format!("Biome name '{name}' was not recognized."),
                "any mask",
            )));
        };
        accepted.push(key.clone());
    }
    Some(Ok(Filter::Biomes { accepted, invert }))
}

pub(super) fn edit(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let keys = call.source.biomes()?;
    let filter = if call.literal == "/replacebiome" {
        let from = args.required("<from>")?;
        if let Some(biomes) = biome_filter(&keys, from) {
            biomes?
        } else {
            Filter::Blocks(call.mask_at(from, "<from>")?)
        }
    } else {
        Filter::All
    };
    let target = resolve(&keys, args.required("<target>")?)?;
    args.finish()?;
    call.require_world()?;
    let selection = if args.flag('p') {
        let p = actor_position(call)?;
        CuboidRegion::new(p, p).into()
    } else {
        call.selection()?
    };
    let mut changed = 0;
    call.edit(|session| {
        changed = session.replace_biomes(&selection, filter, target)?;
        Ok(())
    })?;
    call.info(format!(
        "Biomes were changed for approximately {changed} blocks."
    ))
}

// CoreMcBiomeRegistry uses Minecraft's Util.makeDescriptionId("biome", id).
// Preserve the translation key so the recipient chooses the displayed name.
fn name(key: &Biome) -> String {
    format!("biome.{}", key.key().replace([':', '/'], "."))
}

pub(super) fn list(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let number = match args.option('p') {
        Some(raw) => super::arguments::integer(raw, "[-p <page>]")?,
        None => 1,
    };
    args.finish()?;
    let mut entries = call.source.biomes()?;
    let Some(page) = super::pagination::Page::select(call, number, entries.len())? else {
        return Ok(());
    };
    super::registry_order::sort(&mut entries, Biome::key);
    let selected = &entries[page.range()];
    let names = selected.iter().map(name).collect::<Vec<_>>();
    let rows = selected.iter().zip(&names).map(|(key, title)| {
        [
            rich(key.key(), PRIMARY),
            rich(" (", PRIMARY),
            RichSpan::translatable(title).color(PRIMARY),
            rich(")", PRIMARY),
        ]
    });
    page.reply(call, "Available Biomes", "/biomelist -p %page%", rows)
}

pub(super) fn info(call: &mut Call, args: &mut Arguments) -> Result<()> {
    use super::target_block::{Target, trace};
    use std::collections::HashSet;
    args.finish()?;
    call.require_world()?;
    let (selection, caption) = if args.flag('t') {
        if !call.is_player {
            return Err(Error::message("Raytracing commands require a player!"));
        }
        let p = trace(call, Target::Existing, 300)?
            .ok_or_else(|| Error::message("No block in sight!"))?;
        (
            CuboidRegion::new(p, p).into(),
            "Biomes at line of sight point: ",
        )
    } else if args.flag('p') {
        let p = actor_position(call)?;
        (CuboidRegion::new(p, p).into(), "Biomes at your position: ")
    } else {
        (call.selection()?, "Biomes in your selection: ")
    };
    let region = selection.bounds;
    region.checked_len()?;
    let mut visited = HashSet::new();
    let mut keys = Vec::new();
    for tile in region.tiles() {
        let batch = call.source.snapshot_biomes(tile)?;
        let mut collect = |key: &Biome| {
            if visited.insert(key.clone()) {
                keys.push(key.clone());
            }
        };
        if selection.is_cuboid() {
            // A cuboid includes every key in the palette. Other shapes
            // can exclude every occurrence of a particular biome.
            batch.palette().iter().for_each(collect);
        } else {
            let tile = CuboidRegion::new(tile.min.into(), tile.max.into());
            for slot in selected_slots(&selection, tile, batch.slots(), batch.palette().len()) {
                collect(&batch.palette()[slot]);
            }
        }
    }
    super::registry_order::sort(&mut keys, Biome::key);
    let names = keys.iter().map(name).collect::<Vec<_>>();
    let mut parts = Vec::with_capacity(1 + 2 * keys.len());
    parts.push(rich(caption, PRIMARY));
    for (i, (key, title)) in keys.iter().zip(&names).enumerate() {
        if i != 0 {
            parts.push(rich(", ", PRIMARY));
        }
        parts.push(
            RichSpan::translatable(title)
                .color(PRIMARY)
                .hover(key.key(), None),
        );
    }
    call.source.reply_rich(&parts)?;
    Ok(())
}

fn selected_slots(
    selection: &crate::regions::Selection,
    tile: CuboidRegion,
    slots: &[i32],
    count: usize,
) -> Vec<usize> {
    let mut seen = vec![false; count];
    let mut ordered = Vec::new();
    for (point, &slot) in tile.points().zip(slots) {
        let index = slot as usize;
        if let Some(visited) = seen.get_mut(index)
            && !*visited
            && selection.contains(point)
        {
            *visited = true;
            ordered.push(index);
            if ordered.len() == count {
                break;
            }
        }
    }
    ordered
}

fn actor_position(call: &Call) -> Result<Point> {
    if !call.is_player {
        return Err(Error::message(
            "Command sender must be present in the world to use the -p flag.",
        ));
    }
    Ok(Point::floor(call.pos))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_scans_skip_missing_slots_and_outside_occurrences() {
        use crate::regions::{SelectionMode, Selector};
        let mut selector = Selector::default();
        selector.switch(SelectionMode::Polygon { extend: false });
        selector.set(false, Point::ZERO).unwrap();
        selector.set(true, Point::EAST * 2).unwrap();
        selector.set(true, Point::SOUTH * 2).unwrap();
        let selection = selector.selection().unwrap();
        assert!(!selection.is_cuboid());
        // The lower right triangle is outside. Slot 3 never occurs inside.
        let slots = [-1, 2, 2, 1, 1, 3, 0, 3, 3];
        assert_eq!(
            selected_slots(&selection, selection.bounds, &slots, 4),
            [2, 1, 0]
        );
    }

    #[test]
    fn translation_key_preserves_the_namespace_and_converts_nested_paths() {
        assert_eq!(
            name(&Biome::from_key("minecraft:desert").unwrap()),
            "biome.minecraft.desert"
        );
        assert_eq!(
            name(&Biome::from_key("custom:a/b.c").unwrap()),
            "biome.custom.a.b.c"
        );
    }

    #[test]
    fn arguments_resolve_from_the_live_registry_without_assuming_indices() {
        let keys = ["custom:plains", "minecraft:desert", "minecraft:plains"]
            .map(|key| Biome::from_key(key).unwrap());
        assert_eq!(resolve(&keys, "PLAINS").unwrap(), &keys[2]);
        assert_eq!(resolve(&keys, "custom:plains").unwrap(), &keys[0]);
        assert!(resolve(&keys[..1], "plains").is_err());
        assert!(biome_filter(&keys, "minecraft:desert").is_none());
        assert!(biome_filter(&keys, "$custom:missing").unwrap().is_err());
        assert!(
            matches!(biome_filter(&keys,"!$custom:plains,desert"),Some(Ok(Filter::Biomes{accepted,invert:true})) if accepted==keys[..2])
        );
    }
}
