// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Historical WorldEdit item and block numbers. These were retired before dynamic
//! registry IDs. Always resolve the returned key against the current server.
mod legacy_blocks;
mod legacy_items;

/// Return the historical block state specification. The server must resolve
/// it against its own registry before it can be used in an edit.
pub fn legacy_block(id: i32, data: i32) -> Option<&'static str> {
    if !(0..=4095).contains(&id) || !(0..=15).contains(&data) {
        return None;
    }
    let key = ((id << 4) | data) as u16;
    let index = legacy_blocks::BLOCKS
        .binary_search_by_key(&key, |entry| entry.0)
        .ok()?;
    Some(legacy_blocks::BLOCKS[index].1)
}

/// Historical states sometimes omit properties introduced by later versions.
/// Let the caller compare resolved states instead of comparing literal text.
pub fn legacy_from_block<E>(
    name: &str,
    mut matches: impl FnMut(&str) -> std::result::Result<bool, E>,
) -> std::result::Result<Option<(i32, i32)>, E> {
    use std::{collections::HashMap, sync::LazyLock};
    type Candidates = HashMap<&'static str, Vec<(u16, &'static str)>>;
    static BY_NAME: LazyLock<Candidates> = LazyLock::new(|| {
        let mut by_name = Candidates::new();
        for &(packed, state) in legacy_blocks::BLOCKS {
            if legacy_blocks::ALIASES.binary_search(&packed).is_ok() {
                continue;
            }
            let name = state.split_once('[').map_or(state, |(name, _)| name);
            by_name.entry(name).or_default().push((packed, state));
        }
        by_name
    });
    let mut resolved = None;
    if let Some(states) = BY_NAME.get(name) {
        for &(packed, state) in states {
            if matches(state)? {
                // Known duplicate mappings were removed above. Do not guess
                // if an additional pair resolves to the same live state.
                if resolved.is_some() {
                    return Ok(None);
                }
                resolved = Some((i32::from(packed >> 4), i32::from(packed & 15)));
            }
        }
    }
    Ok(resolved)
}

/// Port of LocalConfiguration.convertLegacyItem and LegacyMapper.getItemFromLegacy.
pub fn legacy_item(value: &str) -> Option<&'static str> {
    let (number, data) = value.split_once(':').unwrap_or((value, "0"));
    let number = u16::try_from(crate::util::numbers::integer(number)?).ok()?;
    let metadata = i8::try_from(crate::util::numbers::integer(data)?).ok()?;
    let data = u16::try_from(metadata).ok()?;
    if number > 4095 || data > 15 {
        return None;
    }
    let key = (number << 4) | data;
    let index = legacy_items::ITEMS
        .binary_search_by_key(&key, |row| row.0)
        .ok()?;
    Some(legacy_items::ITEMS[index].1)
}

/// LocalConfiguration leaves unrecognized IDs and arbitrary names untouched.
pub fn convert_legacy_item(value: &str) -> &str {
    legacy_item(value).unwrap_or(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_lookups_keep_data_bits_and_check_against_live_properties() {
        assert_eq!(legacy_blocks::BLOCKS.len(), 1682);
        for &(key, name) in legacy_blocks::BLOCKS {
            assert_eq!(
                legacy_block(i32::from(key >> 4), i32::from(key & 15)),
                Some(name)
            );
        }
        assert_eq!(legacy_block(17, 4), Some("minecraft:oak_log[axis=x]"));
        let resolved = legacy_from_block::<()>("minecraft:oak_log", |name| {
            Ok(name == "minecraft:oak_log[axis=x]")
        })
        .unwrap();
        assert_eq!(resolved, Some((17, 4)));
        assert_eq!(
            legacy_from_block::<()>("minecraft:water", |name| Ok(
                name == "minecraft:water[level=0]"
            ))
            .unwrap(),
            Some((8, 0))
        );
        assert_eq!(
            legacy_from_block::<()>("minecraft:water", |_| Ok(true)).unwrap(),
            None
        );
        assert_eq!(legacy_blocks::ALIASES.len(), 74);
        assert_eq!(legacy_block(63, 8), Some("minecraft:oak_sign[rotation=8]"));
        assert_eq!(
            legacy_block(68, 2),
            Some("minecraft:oak_wall_sign[facing=north]")
        );
        assert_eq!(legacy_block(-1, 0), None);
        assert_eq!(legacy_block(0, 16), None);
        assert_eq!(legacy_block(4096, 0), None);
        assert_eq!(
            legacy_from_block::<()>("test:stone", |_| panic!("missing key")).unwrap(),
            None
        );
    }

    #[test]
    fn legacy_numbers_select_names_instead_of_raw_runtime_ids() {
        assert_eq!(legacy_item("271"), Some("minecraft:wooden_axe"));
        assert_eq!(legacy_item("345:0"), Some("minecraft:compass"));
        assert_eq!(legacy_item("280"), Some("minecraft:stick"));
        assert_eq!(legacy_item("+２７１:-０"), Some("minecraft:wooden_axe"));
        assert_eq!(legacy_item("-०"), Some("minecraft:air"));
        for raw in [
            "STICK", "Bad Item", "-1", "280:128", "280:256", "271:𝟘", "271:0:1",
        ] {
            assert_eq!(convert_legacy_item(raw), raw);
        }
        for key in [
            "-1",
            "1:16",
            "1:-1",
            "1:0:1",
            "4096",
            "31:0",
            "44:2",
            "minecraft:stone",
        ] {
            assert_eq!(legacy_item(key), None);
        }
    }

    #[test]
    fn all_generated_item_keys_round_trip_with_their_metadata() {
        let items = legacy_items::ITEMS;
        assert_eq!(items.len(), 644);
        assert!(items.windows(2).all(|pair| pair[0].0 < pair[1].0));
        for &(code, name) in items {
            let id = format!("{}:{}", code >> 4, code & 15);
            assert_eq!(legacy_item(&id), Some(name));
        }
    }
}
