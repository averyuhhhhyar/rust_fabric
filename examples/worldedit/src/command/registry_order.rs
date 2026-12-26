// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! The Fabric WorldEdit registry iterates Java HashMap buckets. Match the
//! observable order of ordinary string keys on the pinned JDK. Starting from
//! insertion order matters because equal buckets retain their relative order.
//! No registry IDs or world-specific contents are hardcoded.
fn hash(key: &str) -> u32 {
    let value = key
        .encode_utf16()
        .fold(0u32, |h, c| h.wrapping_mul(31).wrapping_add(u32::from(c)));
    value ^ (value >> 16)
}

pub(super) fn sort<T>(items: &mut [T], key: impl Fn(&T) -> &str) {
    let mut capacity = 16usize;
    while items.len() > capacity / 4 * 3 && capacity < (1 << 30) {
        capacity *= 2;
    }
    let mask = (capacity - 1) as u32;
    items.sort_by_cached_key(|item| hash(key(item)) & mask);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_collision_order_and_resize_thresholds() {
        let mut names = ["minecraft:desert", "minecraft:plains", "minecraft:badlands"];
        sort(&mut names, |s| *s);
        assert_eq!(
            names,
            ["minecraft:badlands", "minecraft:desert", "minecraft:plains"]
        );
        let mut same = ["FB", "Ea"];
        sort(&mut same, |s| *s);
        assert_eq!(same, ["FB", "Ea"]);
        same.reverse();
        sort(&mut same, |s| *s);
        assert_eq!(same, ["Ea", "FB"]);
        let mut keys = ["o", "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "p"];
        sort(&mut keys, |s| *s);
        assert_eq!(keys[0], "p");
        let mut more = keys.to_vec();
        more.push("z");
        sort(&mut more, |s| *s);
        assert_eq!(more[0], "a");
    }
}
