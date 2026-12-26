// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bulk UTF-16 adapters. No Java callbacks or borrowed data survive a call.

use crate::util::string::{close_utf16, distance_utf16, near_utf16};

#[fabric::java_export(class = "dev.rustfabric.worldedit.Strings", abi = "panama")]
fn close(input: &[u16], start: i32) -> i32 {
    let Ok(index) = usize::try_from(start) else {
        return -1;
    };
    input
        .get(index..)
        .and_then(close_utf16)
        .and_then(|offset| i32::try_from(index + offset).ok())
        .unwrap_or(-1)
}

/// Write one inclusive end per outer opening bracket, in encounter order.
/// A final -1 tells Java to stop querying its CharMatcher for an unfinished tail.
#[fabric::java_export(class = "dev.rustfabric.worldedit.Strings", abi = "panama")]
fn boundaries(input: &[u16], ends: &mut [i32]) -> i32 {
    let mut cursor = 0;
    let mut written = 0;
    while cursor < input.len() {
        let Some(offset) = input[cursor..]
            .iter()
            .position(|&unit| unit == u16::from(b'{') || unit == u16::from(b'['))
        else {
            break;
        };
        cursor += offset;
        let Some(end) = ends.get_mut(written) else {
            return -1;
        };
        written += 1;
        let Some(distance) = close_utf16(&input[cursor..]) else {
            *end = -1;
            break;
        };
        cursor += distance;
        let Ok(index) = i32::try_from(cursor) else {
            return -1;
        };
        *end = index;
        cursor += 1;
    }
    i32::try_from(written).unwrap_or(-1)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.Strings", abi = "panama")]
fn distance(left: &[u16], right: &[u16]) -> i32 {
    i32::try_from(distance_utf16(left, right)).unwrap_or(-1)
}

/// Capture map keys once. Keep Java entry order, including ties.
#[fabric::java_export(class = "dev.rustfabric.worldedit.Strings", abi = "panama")]
fn nearest(name: &[u16], keys: &[u16], lengths: &[i32]) -> i32 {
    let mut cursor: usize = 0;
    let mut first_exact = None;
    let mut first_near = None;
    for (index, &size) in lengths.iter().enumerate() {
        let Ok(length) = usize::try_from(size) else {
            return -1;
        };
        let Some(end) = cursor.checked_add(length) else {
            return -1;
        };
        let Some(key) = keys.get(cursor..end) else {
            return -1;
        };
        cursor = end;
        if first_exact.is_none() && key == name {
            first_exact = Some(index);
        } else if first_exact.is_none() && first_near.is_none() && near_utf16(name, key) {
            first_near = Some(index);
        }
    }
    if cursor != keys.len() {
        return -1;
    }
    first_exact
        .or(first_near)
        .and_then(|index| i32::try_from(index).ok())
        .unwrap_or(-1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn outer_ranges_preserve_utf16_units() {
        let s = units("🪓[a,{b:']'}],x[],b{");
        let mut ends = [0; 3];
        assert_eq!(boundaries(&s, &mut ends), 3);
        assert_eq!(ends, [12, 16, -1]);
        assert_eq!(close(&s, 2), 12);
        assert_eq!(close(&[91, 0xd800, 93], 0), 2);
        assert_eq!(close(&s, -1), -1);
        assert_eq!(boundaries(&s, &mut ends[..2]), -1);
    }

    #[test]
    fn fuzzy_ranking_prefers_exact_then_first_near_key() {
        let query = units("stone");
        let keys = units("atonestovestony");
        assert_eq!(nearest(&query, &keys, &[5, 5, 5]), 1);
        assert_eq!(nearest(&query, &units("stovestone"), &[5, 5]), 1);
        assert_eq!(nearest(&query, &units("stonestone"), &[5, 5]), 0);
        assert_eq!(nearest(&query, &keys, &[-1]), -1);
        assert_eq!(nearest(&query, &keys, &[5, 5]), -1);
        assert_eq!(nearest(&query, &keys, &[i32::MAX]), -1);
        assert_eq!(distance(&units("🪓"), &units("x")), 2);
    }
}
