// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! WorldEdit side effects. Each effect has the same two-bit slot as in the Java API.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum SideEffect {
    Lighting = 0,
    Neighbors = 1,
    Update = 2,
    Validation = 3,
    EntityAi = 4,
    Events = 5,
    PoiUpdate = 6,
    Network = 7,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum State {
    Off = 0,
    On = 1,
    Delayed = 2,
}

impl SideEffect {
    pub const ALL: [Self; 8] = [
        Self::Lighting,
        Self::Neighbors,
        Self::Update,
        Self::Validation,
        Self::EntityAi,
        Self::Events,
        Self::PoiUpdate,
        Self::Network,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Lighting => "lighting",
            Self::Neighbors => "neighbors",
            Self::Update => "update",
            Self::Validation => "validation",
            Self::EntityAi => "entity_ai",
            Self::Events => "events",
            Self::PoiUpdate => "poi_update",
            Self::Network => "network",
        }
    }

    pub const fn default_state(self) -> State {
        match self {
            Self::Validation | Self::EntityAi | Self::Events => State::Off,
            _ => State::On,
        }
    }

    pub const fn exposed(self) -> bool {
        !matches!(self, Self::PoiUpdate | Self::Network)
    }

    const fn shift(self) -> u8 {
        self as u8 * 2
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SideEffectSet(u16);

impl Default for SideEffectSet {
    fn default() -> Self {
        Self::defaults()
    }
}

impl SideEffectSet {
    pub fn defaults() -> Self {
        SideEffect::ALL.into_iter().fold(Self(0), |set, effect| {
            set.with(effect, effect.default_state())
        })
    }

    /// WorldEdit disables exposed effects only. Point-of-interest tracking and
    /// network synchronization keep their defaults even in this preset.
    pub fn none() -> Self {
        SideEffect::ALL
            .into_iter()
            .filter(|effect| effect.exposed())
            .fold(Self::defaults(), |set, effect| set.with(effect, State::Off))
    }

    pub const fn bits(self) -> u16 {
        self.0
    }

    pub const fn from_bits(bits: u16) -> Option<Self> {
        // 11 is reserved. A pair is invalid only when both of its bits are set.
        if bits & (bits >> 1) & 0x5555 == 0 {
            Some(Self(bits))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn with(self, effect: SideEffect, state: State) -> Self {
        let shift = effect.shift();
        Self((self.0 & !(3 << shift)) | ((state as u16) << shift))
    }

    pub const fn state(self, effect: SideEffect) -> State {
        match (self.0 >> effect.shift()) & 3 {
            0 => State::Off,
            1 => State::On,
            2 => State::Delayed,
            _ => unreachable!(),
        }
    }

    #[cfg(test)]
    pub const fn does_apply_any(self) -> bool {
        self.0 != 0
    }

    pub const fn should_apply(self, effect: SideEffect) -> bool {
        !matches!(self.state(effect), State::Off)
    }

    pub fn applied(self) -> impl Iterator<Item = SideEffect> {
        SideEffect::ALL
            .into_iter()
            .filter(move |&effect| self.should_apply(effect))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_preset_keeps_internal_updates() {
        let none = SideEffectSet::none();
        assert_eq!(none.bits(), 0x5000);
        assert_eq!(SideEffectSet::default().bits(), 0x5015);
        assert_eq!(
            none.applied().collect::<Vec<_>>(),
            [SideEffect::PoiUpdate, SideEffect::Network]
        );
        assert!(none.does_apply_any());
    }

    #[test]
    fn all_valid_packings_round_trip_and_replace_only_one_slot() {
        let mut valid = 0;
        for bits in 0..=u16::MAX {
            let Some(set) = SideEffectSet::from_bits(bits) else {
                continue;
            };
            valid += 1;
            assert_eq!(set.bits(), bits);
            assert_eq!(set.does_apply_any(), set.applied().next().is_some());
            for (index, effect) in SideEffect::ALL.into_iter().enumerate() {
                assert_eq!(set.state(effect) as u16, (bits >> (index * 2)) & 3);
                assert_eq!(set.applied().any(|e| e == effect), set.should_apply(effect));
                for state in [State::Off, State::On, State::Delayed] {
                    let changed = set.with(effect, state);
                    assert_eq!(changed.state(effect), state);
                    assert_eq!(changed.with(effect, set.state(effect)), set);
                }
            }
        }
        assert_eq!(valid, 3_u32.pow(8));
    }
}
