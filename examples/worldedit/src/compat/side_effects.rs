// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! WorldEdit's immutable Java views keep the eight two-bit states in the
//! low half and the applied-effect mask above them. Reads stay JVM-local.

use crate::util::side_effect_set::{SideEffect, SideEffectSet, State};

fn snapshot(set: SideEffectSet) -> i32 {
    let mask = set
        .applied()
        .fold(0_i32, |mask, effect| mask | (1 << effect as u8));
    i32::from(set.bits()) | (mask << 16)
}

fn state(value: i32) -> Option<State> {
    match value {
        0 => Some(State::Off),
        1 => Some(State::On),
        2 => Some(State::Delayed),
        _ => None,
    }
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.SideEffects", abi = "panama")]
fn exposed() -> i32 {
    SideEffect::ALL
        .into_iter()
        .filter(|effect| effect.exposed())
        .fold(0_i32, |mask, effect| mask | (1 << effect as u8))
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.SideEffects", abi = "panama")]
fn preset(none: bool) -> i32 {
    snapshot(if none {
        SideEffectSet::none()
    } else {
        SideEffectSet::defaults()
    })
}

fn decode(bits: i32) -> Option<SideEffectSet> {
    SideEffectSet::from_bits(bits.try_into().ok()?)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.SideEffects", abi = "panama")]
fn create(bits: i32) -> i32 {
    decode(bits).map_or(-1, snapshot)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.SideEffects", abi = "panama")]
fn update(bits: i32, index: i32, value: i32) -> i32 {
    let (Some(set), Some(&effect), Some(state)) = (
        decode(bits),
        SideEffect::ALL.get(index as usize),
        state(value),
    ) else {
        return -1;
    };
    snapshot(set.with(effect, state))
}

/// Reuse the UTF-16 lengths buffer for the sorted indices. The order of the
/// incoming platform collection breaks ties between identical translations.
#[fabric::java_export(class = "dev.rustfabric.worldedit.SideEffects", abi = "panama")]
fn order(labels: &[u16], lengths: &mut [i32]) -> bool {
    let mut entries = [(&[] as &[u16], 0_i32); SideEffect::ALL.len()];
    let Some(rows) = entries.get_mut(..lengths.len()) else {
        return false;
    };
    let mut rest = labels;
    for (index, (&length, row)) in lengths.iter().zip(rows.iter_mut()).enumerate() {
        let Ok(length) = usize::try_from(length) else {
            return false;
        };
        let Some((label, tail)) = rest.split_at_checked(length) else {
            return false;
        };
        *row = (label, index as i32);
        rest = tail;
    }
    if !rest.is_empty() {
        return false;
    }
    rows.sort_unstable();
    for (slot, &(_, index)) in lengths.iter_mut().zip(rows.iter()) {
        *slot = index;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_sort_as_java_strings_and_preserve_platform_order_for_ties() {
        // A supplementary character precedes U+E000 in UTF-16, but follows it in UTF-8.
        let labels: Vec<_> = "\u{e000}Ax\u{1f63a}AxA".encode_utf16().collect();
        let mut lengths = [1, 2, 2, 2, 1, 0];
        assert!(order(&labels, &mut lengths));
        assert_eq!(lengths, [5, 4, 1, 3, 2, 0]);
        assert!(order(&[], &mut []));
        let mut unpaired = [1, 1];
        assert!(order(&[0xdc00, 0xd800], &mut unpaired));
        assert_eq!(unpaired, [1, 0]);
    }

    #[test]
    fn malformed_labels_do_not_replace_the_callers_lengths() {
        for original in [[0, -1], [0, 0], [0, 2], [1, i32::MAX]] {
            let mut lengths = original;
            assert!(!order(&[42], &mut lengths));
            assert_eq!(lengths, original);
        }
        assert!(!order(&[], &mut [0; SideEffect::ALL.len() + 1]));
    }

    #[test]
    fn snapshots_match_the_rust_set() {
        let defaults = SideEffectSet::defaults();
        let none = SideEffectSet::none();
        assert_eq!(create(i32::from(defaults.bits())), preset(false));
        assert_eq!(create(i32::from(none.bits())), preset(true));
        assert_eq!(exposed(), 0x3f);
        for bits in 0..=u16::MAX {
            if let Some(set) = SideEffectSet::from_bits(bits) {
                let word = create(i32::from(bits));
                assert_eq!(word & 0xffff, i32::from(bits));
                for effect in SideEffect::ALL {
                    assert_eq!(
                        (word >> (16 + effect as u8)) & 1 != 0,
                        set.should_apply(effect)
                    );
                }
            } else {
                assert_eq!(create(i32::from(bits)), -1);
            }
        }
        assert_eq!(create(-1), -1);
        assert_eq!(create(1 << 16), -1);
        assert_eq!(update(0, -1, 0), -1);
        assert_eq!(update(0, 0, 3), -1);
        assert_eq!(update(3, 0, 0), -1);
        assert_eq!(update(0, 0, 2), 0x10002);
    }
}
