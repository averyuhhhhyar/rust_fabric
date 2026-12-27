use super::{BiomeSelector, Change, ItemKey, RegistrationError};
use crate::content::{EntryKey, tags::registry};

/// A change to creature generation or a mob's local spawn cost.
/// A cost never adds the entity to a spawn list. Missing entity types are
/// skipped when Fabric applies the change, including after data reloads.
#[must_use]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BiomeSpawns<'a> {
    /// Chance of another creature group during chunk generation. A large
    /// value can make generation expensive even within Minecraft's 0..=0.9999999 range.
    CreatureProbability(f32),
    /// Each nearby creature contributes its charge to the local potential.
    /// The game compares the resulting cost to the energy budget.
    Charge {
        entity: EntryKey<'a, registry::EntityType>,
        charge: f64,
        energy_budget: f64,
    },
    /// Remove the entity's spawn cost without changing spawn weights.
    ClearCharge(EntryKey<'a, registry::EntityType>),
}

impl BiomeSpawns<'_> {
    /// Apply in the replacements phase at registry construction.
    /// Use a unique modification ID within your mod's namespace.
    pub fn register<'s>(
        self,
        id: &str,
        selector: impl Into<BiomeSelector<'s>>,
    ) -> Result<(), RegistrationError> {
        if !fabric_bindings::CONTENT_BIOME_SPAWNS {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.biome_spawns]__");
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
        super::append(ItemKey::parse(id)?, selector, Change::Spawns(self))
    }

    pub(super) fn encode(self, tail: &mut Vec<u8>) -> Result<(), RegistrationError> {
        match self {
            Self::CreatureProbability(chance) if (0.0..=0.999_999_9).contains(&chance) => {
                tail.push(0);
                tail.extend(chance.to_be_bytes());
            }
            Self::Charge {
                entity,
                charge,
                energy_budget,
            } if charge.is_finite()
                && charge >= 0.0
                && energy_budget.is_finite()
                && energy_budget >= 0.0 =>
            {
                tail.push(1);
                super::selector::write(tail, entity.as_str())?;
                tail.extend(charge.to_be_bytes());
                tail.extend(energy_budget.to_be_bytes());
            }
            Self::ClearCharge(entity) => {
                tail.push(2);
                super::selector::write(tail, entity.as_str())?;
            }
            _ => return Err(RegistrationError::InvalidBiomeSpawn),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generation_probability_cannot_request_an_unbounded_loop() {
        let mut out = Vec::new();
        for chance in [
            1.0,
            0.999_999_9f32.next_up(),
            -f32::EPSILON,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ] {
            assert_eq!(
                BiomeSpawns::CreatureProbability(chance).encode(&mut out),
                Err(RegistrationError::InvalidBiomeSpawn)
            );
        }
        assert!(out.is_empty());
        for p in [0.0, 0.999_999_9] {
            out.clear();
            BiomeSpawns::CreatureProbability(p)
                .encode(&mut out)
                .unwrap();
            assert_eq!(out[0], 0);
            assert_eq!(&out[1..], p.to_be_bytes());
        }
    }

    #[test]
    fn charge_and_budget_are_finite_nonnegative_and_in_fabric_order() {
        let entity = EntryKey::parse("a:b").unwrap();
        let rule = |charge, energy_budget| BiomeSpawns::Charge {
            entity,
            charge,
            energy_budget,
        };
        let mut out = Vec::new();
        for bad in [-0.1, f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
            for candidate in [rule(bad, 0.0), rule(0.0, bad)] {
                assert_eq!(
                    candidate.encode(&mut out),
                    Err(RegistrationError::InvalidBiomeSpawn)
                );
            }
        }
        assert!(out.is_empty());
        rule(0.25, 2.5).encode(&mut out).unwrap();
        assert_eq!(&out[..6], b"\x01\x00\x03a:b");
        assert_eq!(&out[6..14], 0.25f64.to_be_bytes());
        assert_eq!(&out[14..], 2.5f64.to_be_bytes());
        out.clear();
        BiomeSpawns::ClearCharge(entity).encode(&mut out).unwrap();
        assert_eq!(out, b"\x02\x00\x03a:b");
    }
}
