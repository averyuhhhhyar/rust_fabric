// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Historical WorldEdit item numbers. These were retired before dynamic
//! registry IDs. Always resolve the returned key against the current server.
mod legacy_items;

/// Port of LocalConfiguration.convertLegacyItem and LegacyMapper.getItemFromLegacy.
pub fn legacy_item(value: &str) -> Option<&'static str> {
    let (number, data) = value.split_once(':').unwrap_or((value, "0"));
    let number = number.parse::<u16>().ok()?;
    let data = data.parse::<u16>().ok()?;
    if number > 4095 || data > 15 {
        return None;
    }
    let key = (number << 4) | data;
    let index = legacy_items::ITEMS
        .binary_search_by_key(&key, |row| row.0)
        .ok()?;
    Some(legacy_items::ITEMS[index].1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_numbers_select_names_instead_of_raw_runtime_ids() {
        assert_eq!(legacy_item("271"), Some("minecraft:wooden_axe"));
        assert_eq!(legacy_item("345:0"), Some("minecraft:compass"));
        assert_eq!(legacy_item("280"), Some("minecraft:stick"));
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
