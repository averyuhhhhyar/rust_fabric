//! One compact inventory and numeric payload per event. Numeric selectors
//! use the three free scalar words first. Only larger tuples need an array.
use super::Filter;
use anyhow::{Result, ensure};
use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub struct Snapshot {
    pub inventory: bool,
    pub position: bool,
    pub velocity: bool,
    pub health: bool,
}

impl Snapshot {
    pub const INVENTORY: u8 = 1;
    pub const POSITION: u8 = 2;
    pub const VELOCITY: u8 = 4;
    pub const HEALTH: u8 = 8;

    fn from_bits(bits: u8) -> Self {
        Self {
            inventory: bits & Self::INVENTORY != 0,
            position: bits & Self::POSITION != 0,
            velocity: bits & Self::VELOCITY != 0,
            health: bits & Self::HEALTH != 0,
        }
    }

    pub(super) fn parse(token: &str) -> Result<Self> {
        let bits = token.parse::<u8>()?;
        let fields = Self::from_bits(bits);
        ensure!(
            bits != 0 && bits == fields.bits() && bits.to_string() == token,
            "invalid player snapshot fields {token:?}"
        );
        Ok(fields)
    }

    pub fn bits(&self) -> u8 {
        (u8::from(self.inventory) * Self::INVENTORY)
            | (u8::from(self.position) * Self::POSITION)
            | (u8::from(self.velocity) * Self::VELOCITY)
            | (u8::from(self.health) * Self::HEALTH)
    }

    pub fn is_empty(&self) -> bool {
        self.bits() == 0
    }

    pub fn union<'f>(groups: impl IntoIterator<Item = &'f Filter>) -> Self {
        Self::from_bits(
            groups
                .into_iter()
                .fold(0, |bits, group| bits | group.snapshot.bits()),
        )
    }

    fn words(self) -> usize {
        3 * (usize::from(self.position) + usize::from(self.velocity)) + usize::from(self.health)
    }

    /// The mask occupies scalar 0. Place an entire vector in scalars 1..=3.
    pub fn inline(self) -> usize {
        self.words().min(3)
    }

    /// Extra words always contain velocity, health or both, in that order.
    pub fn overflow(self) -> usize {
        self.words().saturating_sub(3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_payload_fits_the_available_slots() {
        for mask in 1_u8..=15 {
            let fields = Snapshot::parse(&mask.to_string()).unwrap();
            assert_eq!(fields.bits(), mask);
            assert!(fields.inline() <= 3);
            assert!(matches!(fields.overflow(), 0 | 1 | 3 | 4));
            assert_eq!(fields.inline() + fields.overflow(), fields.words());
        }
        for invalid in ["", "0", "01", "+1", "16", "-1", "256"] {
            assert!(Snapshot::parse(invalid).is_err(), "{invalid:?}");
        }
    }
}
