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

/// Block required below the spawn location. Tags follow datapack reloads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Block(&'static str),
    Tag(&'static str),
}

/// A natural spawn attempt after vanilla placement and the declared filters.
/// This is a value snapshot. The predicate can run on a world generation
/// worker, so keep it short and independent of live game objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpawnSite {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub sea_level: i32,
    /// Maximum of block and effective sky brightness, in 0..=15.
    pub brightness: u8,
    /// True on initial chunk generation, false during normal spawning.
    pub chunk_generation: bool,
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
    height: (i32, i32),
    light: (u8, u8),
    surface: Option<Surface>,
    pub(super) predicate: Option<fn(SpawnSite) -> bool>,
}

impl GroundSpawn {
    pub const fn new(biomes: Biomes, weight: u16, min_group: u8, max_group: u8) -> Self {
        Self {
            biomes,
            weight,
            min_group,
            max_group,
            height: (i32::MIN, i32::MAX),
            light: (0, 15),
            surface: None,
            predicate: None,
        }
    }

    /// Restrict natural and chunk generation spawns to inclusive block Y bounds.
    pub const fn height(mut self, min: i32, max: i32) -> Self {
        self.height = (min, max);
        self
    }

    /// Restrict local brightness (including effective sky light), inclusive.
    pub const fn brightness(mut self, min: u8, max: u8) -> Self {
        self.light = (min, max);
        self
    }

    /// Require this block or tag in addition to vanilla ground checks.
    pub const fn on(mut self, surface: Surface) -> Self {
        self.surface = Some(surface);
        self
    }

    /// Apply a final Rust check only to natural and chunk generation spawns.
    /// No native call is made on a vanilla or declarative filter rejection.
    pub fn predicate(mut self, test: fn(SpawnSite) -> bool) -> Self {
        if !fabric_bindings::CONTENT_MOB_PREDICATE {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.mob_predicate]__");
        }
        self.predicate = Some(test);
        self
    }

    pub(super) fn encode(
        self,
        category: MobCategory,
        out: &mut Vec<u8>,
    ) -> Result<(), RegistrationError> {
        if !matches!(category, MobCategory::Monster | MobCategory::Creature)
            || self.height.0 > self.height.1
            || self.light.0 > self.light.1
            || self.light.1 > 15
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
        let (surface, name) = match self.surface {
            None => (0, None),
            Some(Surface::Block(name)) => (1, Some(name)),
            Some(Surface::Tag(name)) => (2, Some(name)),
        };
        let height = self.height != (i32::MIN, i32::MAX);
        let light = self.light != (0, 15);
        out.push(
            surface
                | (u8::from(height) << 2)
                | (u8::from(light) << 3)
                | (u8::from(self.predicate.is_some()) << 4),
        );
        if let Some(name) = name {
            super::write_key(name, out)?;
        }
        if height {
            out.extend(self.height.0.to_be_bytes());
            out.extend(self.height.1.to_be_bytes());
        }
        if light {
            out.extend([self.light.0, self.light.1]);
        }
        Ok(())
    }
}

#[doc(hidden)]
pub fn check(
    slot: i32,
    x: i32,
    y: i32,
    z: i32,
    sea_level: i32,
    brightness: i32,
    generation: i32,
) -> i32 {
    let Some(test) = super::FACTORIES
        .get()
        .and_then(|table| table.get(slot as usize))
        .and_then(|handler| handler.predicate)
    else {
        return -1;
    };
    if !(0..=15).contains(&brightness) || !(0..=1).contains(&generation) {
        return -1;
    }
    i32::from(test(SpawnSite {
        x,
        y,
        z,
        sea_level,
        brightness: brightness as u8,
        chunk_generation: generation == 1,
    }))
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
    fn placement_filters_are_checked_before_transfer() {
        let rule = GroundSpawn::new(Biomes::Overworld, 1, 1, 1);
        for invalid in [
            rule.height(10, -5),
            rule.brightness(2, 1),
            rule.brightness(0, 16),
            rule.on(Surface::Block("missing")),
            rule.on(Surface::Tag("bad:TAG")),
        ] {
            assert!(
                invalid
                    .encode(MobCategory::Creature, &mut Vec::new())
                    .is_err()
            );
        }
        let mut data = Vec::new();
        rule.height(-1, 1)
            .brightness(8, 8)
            .on(Surface::Block("a:b"))
            .encode(MobCategory::Creature, &mut data)
            .unwrap();
        assert_eq!(
            data,
            b"\0\x01\x01\x01\0\x0d\0\x03a:b\xff\xff\xff\xff\0\0\0\x01\x08\x08"
        );
        assert_eq!(check(-1, 0, 0, 0, 0, 0, 0), -1);
    }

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
        assert_eq!(data, b"\x01\x0e\x03\x05\x04\0\x09demo:pine\0");
    }
}
