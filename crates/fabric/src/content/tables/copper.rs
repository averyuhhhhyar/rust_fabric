//! Registration of a complete weathering and waxing family in one operation.
use super::{BATCH, BlockKey, NEXT, RULES, RegistrationError, WAX};

/// Four registered block keys in increasing order of oxidation. Supply
/// ordinary blocks for the waxed family and [crate::content::Block::weathering]
/// blocks with the corresponding [super::CopperAge] for the weathering family.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CopperStages<'a> {
    pub unaffected: BlockKey<'a>,
    pub exposed: BlockKey<'a>,
    pub weathered: BlockKey<'a>,
    pub oxidized: BlockKey<'a>,
}

const COLLECTION: u8 = 13;

impl<'a> CopperStages<'a> {
    fn ids(self) -> [&'a str; 4] {
        [self.unaffected, self.exposed, self.weathered, self.oxidized].map(BlockKey::as_str)
    }

    /// Register the three oxidation transitions and four wax mappings together.
    /// Call on the unwaxed family during common initialization. All eight keys
    /// must be distinct and owned by this mod. The engine resolves their actual
    /// block types and ages after block registration, before changing the tables.
    pub fn register_weathering(self, waxed: Self) -> Result<(), RegistrationError> {
        if !fabric_bindings::CONTENT_COPPER_COLLECTION {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.copper_collection]__");
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
        register(self, waxed)
    }
}

fn register(
    weathering: CopperStages<'_>,
    waxed: CopperStages<'_>,
) -> Result<(), RegistrationError> {
    use RegistrationError::*;
    let first = weathering.unaffected.as_str();
    RULES.with_borrow_mut(|rules| {
        let rules = rules.as_mut().ok_or(OutsideInitializer)?;
        let ids = weathering.ids().into_iter().chain(waxed.ids());
        let mut bytes = Vec::new();
        let mut family = std::collections::BTreeSet::new();
        for (index, name) in ids.enumerate() {
            if name.split_once(':').map(|(owner, _)| owner) != Some(rules.owner) {
                return Err(ForeignNamespace);
            }
            if !family.insert(name) {
                return Err(InvalidTableRule);
            }
            if rules.families.contains(name)
                || [NEXT, WAX].into_iter().any(|op| {
                    let links = &rules.links[op as usize];
                    links.entries.contains_key(name) || links.incoming.contains(name)
                })
            {
                return Err(Duplicate);
            }
            if index != 0 {
                let n = u16::try_from(name.len()).map_err(|_| DescriptorFull)?;
                if bytes.len() + 2 + name.len() > 65536 {
                    return Err(DescriptorFull);
                }
                bytes.extend(n.to_be_bytes());
                bytes.extend_from_slice(name.as_bytes());
            }
        }
        BATCH.with(|batch| batch.append_action(first, COLLECTION, &bytes))?;
        rules
            .families
            .extend(family.into_iter().map(Box::<str>::from));
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::super::{initialize, record, take};
    use super::*;
    use RegistrationError::*;

    fn group([a, b, c, d]: [&str; 4]) -> CopperStages<'_> {
        CopperStages {
            unaffected: BlockKey::parse(a).unwrap(),
            exposed: BlockKey::parse(b).unwrap(),
            weathered: BlockKey::parse(c).unwrap(),
            oxidized: BlockKey::parse(d).unwrap(),
        }
    }

    #[test]
    fn all_eight_endpoints_are_reserved_atomically() {
        let weathering = group(["a:1", "a:2", "a:3", "a:4"]);
        let waxed = group(["a:5", "a:6", "a:7", "a:8"]);
        assert_eq!(register(weathering, waxed), Err(OutsideInitializer));
        assert_eq!(
            initialize("a", || {
                assert_eq!(
                    register(
                        weathering,
                        CopperStages {
                            oxidized: weathering.unaffected,
                            ..waxed
                        }
                    ),
                    Err(InvalidTableRule)
                );
                assert_eq!(
                    register(
                        weathering,
                        CopperStages {
                            oxidized: BlockKey::parse("other:x").unwrap(),
                            ..waxed
                        }
                    ),
                    Err(ForeignNamespace)
                );
                register(weathering, waxed).unwrap();
                assert_eq!(register(weathering, waxed), Err(Duplicate));
                for key in weathering.ids().into_iter().chain(waxed.ids()) {
                    for op in [NEXT, WAX] {
                        assert_eq!(
                            record(key, op, &[], Some(BlockKey::parse("a:x").unwrap())),
                            Err(Duplicate)
                        );
                        assert_eq!(
                            record("a:x", op, &[], Some(BlockKey::parse(key).unwrap())),
                            Err(Duplicate)
                        );
                    }
                }
                0
            }),
            0
        );
        let mut output = [0; 45];
        assert_eq!(take(&mut output), 45);
        assert_eq!(&output[..10], b"RFC2\0\x03a:1\r");
        for (index, chunk) in output[10..].as_chunks::<5>().0.iter().enumerate() {
            assert_eq!(chunk, &[0, 3, b'a', b':', b'2' + index as u8]);
        }
        assert_eq!(
            initialize("a", || {
                record("a:x", WAX, &[], Some(waxed.oxidized)).unwrap();
                assert_eq!(register(weathering, waxed), Err(Duplicate));
                record("a:1", NEXT, &[], Some(weathering.exposed)).unwrap();
                -2
            }),
            -2
        );
    }
}
