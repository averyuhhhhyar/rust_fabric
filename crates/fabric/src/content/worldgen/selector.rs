use super::{Biomes, PlacedFeatureKey, RegistrationError};
use crate::content::{EntryKey, tags::registry};

/// Match an existing biome group and constrain it by registry information
/// available in Fabric's biome selection context. All supplied conditions
/// must hold. This describes possible generation, not a particular chunk.
#[must_use]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BiomeSelector<'a> {
    pub(super) group: Biomes,
    placement: Option<PlacedFeatureKey<'a>>,
    structure: Option<EntryKey<'a, registry::Structure>>,
}

impl From<Biomes> for BiomeSelector<'_> {
    fn from(group: Biomes) -> Self {
        Self::new(group)
    }
}

impl<'a> BiomeSelector<'a> {
    pub const fn new(group: Biomes) -> Self {
        Self {
            group,
            placement: None,
            structure: None,
        }
    }

    /// Require this placed feature to be present in the selection context.
    /// A later call replaces this constraint. A missing feature never matches.
    pub fn has_placement(mut self, key: PlacedFeatureKey<'a>) -> Self {
        if !fabric_bindings::CONTENT_HAS_PLACEMENT {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.has_placement]__");
        }
        self.placement = Some(key);
        self
    }

    /// Require the structure's biome set to include the selected biome.
    /// This does not request a structure start or load a chunk. A later
    /// call replaces the required structure.
    pub fn valid_for_structure(mut self, key: EntryKey<'a, registry::Structure>) -> Self {
        if !fabric_bindings::CONTENT_VALID_STRUCTURE {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.valid_structure]__");
        }
        self.structure = Some(key);
        self
    }

    pub(super) fn encode(self, tail: &mut Vec<u8>) -> Result<u8, RegistrationError> {
        let mut code = match self.group {
            Biomes::Overworld => 0,
            Biomes::Nether => 1,
            Biomes::End => 2,
            Biomes::Key(name) | Biomes::Tag(name) => {
                write(tail, super::ItemKey::parse(name)?.as_str())?;
                if matches!(self.group, Biomes::Key(_)) {
                    3
                } else {
                    4
                }
            }
        };
        if let Some(key) = self.placement {
            write(tail, key.as_str())?;
            code |= 32;
        }
        if let Some(key) = self.structure {
            write(tail, key.as_str())?;
            code |= 64;
        }
        Ok(code)
    }
}

pub(super) fn write(data: &mut Vec<u8>, key: &str) -> Result<(), RegistrationError> {
    let size = u16::try_from(key.len()).map_err(|_| RegistrationError::DescriptorFull)?;
    data.extend(size.to_be_bytes());
    data.extend_from_slice(key.as_bytes());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn constraints_are_canonical_and_replacing_one_retains_the_other() {
        let mut data = Vec::new();
        let first = BiomeSelector::new(Biomes::Tag("a:c"))
            .valid_for_structure(EntryKey::parse("a:old").unwrap())
            .has_placement(PlacedFeatureKey::parse("b:d").unwrap())
            .valid_for_structure(EntryKey::parse("d:e").unwrap());
        assert_eq!(first.encode(&mut data).unwrap(), 4 | 32 | 64);
        assert_eq!(data, b"\0\x03a:c\0\x03b:d\0\x03d:e");
        data.clear();
        assert_eq!(BiomeSelector::new(Biomes::End).encode(&mut data), Ok(2));
        assert!(data.is_empty());
    }
}
