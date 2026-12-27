//! Register one ground-spawn entry per mob. Biome selection runs when
//! Minecraft builds its biome data, including datapack-defined biomes.
use super::{MobCategory, MobType, RegistrationError};

/// A selector for the biome spawn list. These are biome IDs or biome tags,
/// not dimension identifiers. A biome can belong to more than one dimension.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Biomes {
    Overworld,
    Nether,
    End,
    Key(&'static str),
    Tag(&'static str),
}

/// Weighted ground spawns. Minecraft still enforces mob caps and placement
/// tests. Monsters use the normal dark-spawn rule; creatures use the base mob
/// rule. Explicitly registered spawn eggs remain independent.
#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct GroundSpawn {
    biomes: Biomes,
    weight: u16,
    min_group: u8,
    max_group: u8,
}

impl GroundSpawn {
    pub const fn new(biomes: Biomes, weight: u16, min_group: u8, max_group: u8) -> Self {
        Self {
            biomes,
            weight,
            min_group,
            max_group,
        }
    }

    pub(super) fn encode(
        self,
        category: MobCategory,
        out: &mut Vec<u8>,
    ) -> Result<(), RegistrationError> {
        if !matches!(category, MobCategory::Monster | MobCategory::Creature)
            || self.weight == 0
            || self.min_group == 0
            || self.max_group < self.min_group
        {
            return Err(RegistrationError::InvalidGroundSpawn);
        }
        out.extend(self.weight.to_be_bytes());
        out.extend([self.min_group, self.max_group]);
        let (kind, key) = match self.biomes {
            Biomes::Overworld => (0, None),
            Biomes::Nether => (1, None),
            Biomes::End => (2, None),
            Biomes::Key(name) => (3, Some(name)),
            Biomes::Tag(name) => (4, Some(name)),
        };
        out.push(kind);
        if let Some(name) = key {
            super::write_key(name, out)?;
        }
        Ok(())
    }
}

impl MobType {
    /// Add this type to the selected biomes during common initialization.
    /// Only Creature and Monster have ground placement rules. Weight and
    /// both inclusive group bounds must be positive. Replaces an earlier rule.
    pub fn natural_spawn(mut self, rule: GroundSpawn) -> Self {
        if !fabric_bindings::CONTENT_MOB_SPAWN {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.mob_spawn]__");
        }
        self.spawn = Some(rule);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn biome_keys_tags_and_inclusive_bounds() {
        for rule in [
            GroundSpawn::new(Biomes::End, 0, 1, 1),
            GroundSpawn::new(Biomes::Nether, 1, 0, 1),
            GroundSpawn::new(Biomes::Overworld, 1, 2, 1),
            GroundSpawn::new(Biomes::Key("unqualified"), 1, 1, 1),
            GroundSpawn::new(Biomes::Tag("example:"), 1, 1, 1),
        ] {
            assert!(rule.encode(MobCategory::Creature, &mut Vec::new()).is_err());
        }
        let rule = GroundSpawn::new(Biomes::Tag("demo:pine"), 270, 3, 5);
        assert!(
            rule.encode(MobCategory::WaterCreature, &mut Vec::new())
                .is_err()
        );
        let mut data = Vec::new();
        rule.encode(MobCategory::Monster, &mut data).unwrap();
        assert_eq!(data, b"\x01\x0e\x03\x05\x04\0\x09demo:pine");
    }
}
