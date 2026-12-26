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

#[cfg(test)]
mod tests {
    use super::*;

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
