//! Biome decoration during chunk generation. Declarations refer to registry
//! keys only. No game objects or chunk generators are retained by Rust.
//!
//! ```no_run
//! use fabric::content::{RegistrationError, mob::Biomes, ore};
//!
//! fn register() -> Result<(), RegistrationError> {
//!     ore!(
//!         "amber:amethyst_vein",
//!         block = "minecraft:amethyst_block",
//!         replaces = "#minecraft:stone_ore_replaceables",
//!         size = 8,
//!         attempts = 3,
//!         height = -8..=24,
//!         discard_air = 0.5,
//!     )?.underground_ore(Biomes::Key("minecraft:plains"))
//! }
//! ```

mod climate;
pub use climate::BiomePatch;

use super::{ItemKey, RegistrationError, batch::Batch, mob::Biomes};

/// A generated or previously registered placed feature. A resource alone
/// does not change biome generation. Call [Self::underground_ore] or
/// [Self::vegetation] during common initialization to select a biome.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PlacedFeatureKey<'a>(ItemKey<'a>);

impl<'a> PlacedFeatureKey<'a> {
    /// Refer to a placed feature supplied in this mod's data pack.
    pub fn parse(name: &'a str) -> Result<Self, RegistrationError> {
        ItemKey::parse(name).map(Self)
    }

    pub const fn as_str(self) -> &'a str {
        self.0.as_str()
    }

    /// Append a placed feature to the underground ores decoration step.
    /// A biome can occur in multiple dimensions. Each feature accepts one
    /// selector per mod. Use a biome tag for a custom group of biomes.
    pub fn underground_ore(self, biomes: Biomes) -> Result<(), RegistrationError> {
        if !fabric_bindings::CONTENT_BIOME_ORES {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.biome_ores]__");
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
        append(self.0, biomes, Change::Ore)
    }

    /// Place this feature in the vegetation decoration step. Use a biome
    /// tag for a custom group. All dimensions with that biome are affected.
    pub fn vegetation(self, biomes: Biomes) -> Result<(), RegistrationError> {
        if !fabric_bindings::CONTENT_VEGETATION {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.vegetation]__");
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
        append(self.0, biomes, Change::Vegetation)
    }
}

// The low three bits of a rule select a biome group, key or tag.
enum Change {
    Ore,
    Vegetation,
    Climate(BiomePatch),
}

thread_local! {
    static BATCH: Batch = const { Batch::new() };
}

pub(super) fn initialize(owner: &'static str, run: impl FnOnce() -> i32) -> i32 {
    Batch::initialize(&BATCH, owner, b"RFO3", run)
}

fn append(key: ItemKey<'_>, biomes: Biomes, change: Change) -> Result<(), RegistrationError> {
    let mut tail = Vec::new();
    let kind = match biomes {
        Biomes::Overworld => 0,
        Biomes::Nether => 1,
        Biomes::End => 2,
        Biomes::Key(name) | Biomes::Tag(name) => {
            let id = ItemKey::parse(name)?.as_str();
            let size = u16::try_from(id.len()).map_err(|_| RegistrationError::DescriptorFull)?;
            tail.extend(size.to_be_bytes());
            tail.extend_from_slice(id.as_bytes());
            if matches!(biomes, Biomes::Key(_)) {
                3
            } else {
                4
            }
        }
    };
    let operation = match change {
        Change::Ore => 0,
        Change::Vegetation => 8,
        Change::Climate(update) => {
            update.encode(&mut tail)?;
            16
        }
    };
    BATCH
        .with(|batch| batch.push_record(key.as_str(), None, kind | operation, &tail))
        .map(|_| ())
}

pub(super) fn take(out: &mut [u8]) -> i32 {
    BATCH.with(|batch| batch.take(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn biome_targets_are_unique_and_scoped_to_common_initialization() {
        let a = ItemKey::parse("a:q").unwrap();
        let b = ItemKey::parse("a:r").unwrap();
        assert_eq!(
            append(a, Biomes::End, Change::Ore),
            Err(RegistrationError::OutsideInitializer)
        );
        assert_eq!(
            initialize("a", || {
                assert_eq!(
                    append(a, Biomes::Tag("#a:gem"), Change::Ore),
                    Err(RegistrationError::InvalidKey)
                );
                assert_eq!(
                    append(ItemKey::parse("b:q").unwrap(), Biomes::End, Change::Ore),
                    Err(RegistrationError::ForeignNamespace)
                );
                append(a, Biomes::Tag("a:t"), Change::Ore).unwrap();
                assert_eq!(
                    append(a, Biomes::Overworld, Change::Vegetation),
                    Err(RegistrationError::Duplicate)
                );
                append(b, Biomes::Key("c:f"), Change::Vegetation).unwrap();
                0
            }),
            0
        );
        let mut out = [0; 64];
        let n = take(&mut out);
        assert_eq!(
            &out[..n as usize],
            b"RFO3\0\x03a:q\x04\0\x03a:t\0\x03a:r\x0b\0\x03c:f"
        );
        assert_eq!(take(&mut out), -1);
    }
}
