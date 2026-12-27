//! Write Fabric content registries during common initialization. Entries refer
//! to keys in this mod's namespace. Resolution takes place after registering
//! the mod's blocks and items, before gameplay or the first registry snapshot.
//!
//! ```no_run
//! use fabric::content::{Block, BlockKey, RegistrationError, tables::{CopperAge, LandPath}};
//!
//! fn register() -> Result<(), RegistrationError> {
//!     let bright = BlockKey::parse("amber:bright")?
//!         .register(Block::new().weathering(CopperAge::Unaffected))?;
//!     let dull = BlockKey::parse("amber:dull")?
//!         .register(Block::new().weathering(CopperAge::Exposed))?;
//!     bright.oxidizes_to(dull)?;
//!     dull.land_path(Some(LandPath::Sticky), None)?;
//!     Ok(())
//! }
//! ```
use super::{BlockKey, ItemKey, RegistrationError, batch::Batch};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
};

/// The vanilla weathering age used when counting nearby copper blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum CopperAge {
    Unaffected = 0,
    Exposed = 1,
    Weathered = 2,
    Oxidized = 3,
}

/// Static land path classifications. The wire uses explicit tags, independent
/// of the game's enum ordinals. Use `None` to retain vanilla classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum LandPath {
    Blocked = 1,
    Open = 2,
    Walkable = 3,
    WalkableDoor = 4,
    DropDown = 5,
    PowderSnow = 6,
    OnTopOfPowderSnow = 7,
    Fence = 8,
    Lava = 9,
    Water = 10,
    WaterBorder = 11,
    Rail = 12,
    UnpassableRail = 13,
    FireInNeighbor = 14,
    Fire = 15,
    DamagingInNeighbor = 16,
    Damaging = 17,
    DoorOpen = 18,
    DoorWoodClosed = 19,
    DoorIronClosed = 20,
    Breach = 21,
    Leaves = 22,
    Sticky = 23,
    AvoidInAir = 24,
    DamageCautious = 25,
    OnTopOfDropDown = 26,
    BigMobsCloseToDanger = 27,
}

#[derive(Default)]
struct Rules {
    owner: &'static str,
    links: [Links; 6],
}

#[derive(Default)]
struct Links {
    entries: BTreeMap<Box<str>, Box<str>>,
    incoming: BTreeSet<Box<str>>,
}

thread_local! {
    static BATCH: Batch = const { Batch::new() };
    static RULES: RefCell<Option<Rules>> = const { RefCell::new(None) };
}

pub(super) fn initialize(owner: &'static str, run: impl FnOnce() -> i32) -> i32 {
    Batch::initialize(&BATCH, owner, b"RFC2", || {
        RULES.set(Some(Rules {
            owner,
            ..Rules::default()
        }));
        let status = run();
        RULES.set(None);
        status
    })
}

#[doc(hidden)]
pub fn take(out: &mut [u8]) -> i32 {
    BATCH.with(|b| b.take(out))
}

const FIRE: u8 = 1;
const PATH: u8 = 2;
const NEXT: u8 = 3;
const WAX: u8 = 4;
const FARMER: u8 = 5;

fn record(
    key: &str,
    op: u8,
    tail: &[u8],
    target: Option<BlockKey<'_>>,
) -> Result<(), RegistrationError> {
    use RegistrationError::*;
    RULES.with_borrow_mut(|rules| {
        let r = rules.as_mut().ok_or(OutsideInitializer)?;
        let owned = |name: &str| name.split_once(':').is_some_and(|(ns, _)| ns == r.owner);
        if !owned(key) {
            return Err(ForeignNamespace);
        }
        if r.links[op as usize].entries.contains_key(key) {
            return Err(Duplicate);
        }
        let dest = target.map(BlockKey::as_str).unwrap_or_default();
        if !dest.is_empty() {
            if !owned(dest) {
                return Err(ForeignNamespace);
            }
            if r.links[op as usize].incoming.contains(dest) {
                return Err(Duplicate);
            }
            // Oxidation chains are acyclic and may be declared in any order.
            // A waxed block is a terminal variant outside the unwaxed chain.
            let next = &r.links[NEXT as usize];
            let wax = &r.links[WAX as usize];
            if op == WAX
                && (key == dest
                    || wax.entries.contains_key(dest)
                    || wax.incoming.contains(key)
                    || next.entries.contains_key(dest)
                    || next.incoming.contains(dest))
            {
                return Err(InvalidTableRule);
            }
            if op == NEXT {
                if wax.incoming.contains(dest) || wax.incoming.contains(key) {
                    return Err(InvalidTableRule);
                }
                let mut cursor = dest;
                loop {
                    if cursor == key {
                        return Err(InvalidTableRule);
                    }
                    let Some(dst) = next.entries.get(cursor) else {
                        break;
                    };
                    cursor = dst;
                }
            }
            let n = u16::try_from(dest.len()).map_err(|_| DescriptorFull)?;
            let mut buf = n.to_be_bytes().to_vec();
            buf.extend_from_slice(dest.as_bytes());
            BATCH.with(|b| b.append_action(key, op, &buf))?;
            r.links[op as usize].incoming.insert(dest.into());
        } else {
            BATCH.with(|b| b.append_action(key, op, tail))?;
        }
        r.links[op as usize].entries.insert(key.into(), dest.into());
        Ok(())
    })
}

macro_rules! select {
    ($feature:ident, $key:literal) => {
        if !fabric_bindings::$feature {
            let _: crate::Result<()> =
                fabric_bindings::omitted(concat!("__rustfabric_use_v2[content.", $key, "]__"));
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
    };
}

impl BlockKey<'_> {
    /// Vanilla fire spread and consumption odds, in that order. Neither is a percentage.
    pub fn flammable(self, ignite_odds: u8, burn_odds: u8) -> Result<Self, RegistrationError> {
        select!(CONTENT_FIRE_ODDS, "fire_odds");
        record(self.as_str(), FIRE, &[ignite_odds, burn_odds], None)?;
        Ok(self)
    }

    /// Override traversal through this block, adjacent to it, or both.
    pub fn land_path(
        self,
        here: Option<LandPath>,
        nearby: Option<LandPath>,
    ) -> Result<Self, RegistrationError> {
        select!(CONTENT_LAND_PATH, "land_path");
        if here.is_none() && nearby.is_none() {
            return Err(RegistrationError::InvalidTableRule);
        }
        record(
            self.as_str(),
            PATH,
            &[here.map_or(0, |p| p as u8), nearby.map_or(0, |p| p as u8)],
            None,
        )?;
        Ok(self)
    }

    /// Set the next stage and its reverse axe scraping operation. For natural
    /// random ticking, use [crate::content::Block::weathering] on both stages.
    pub fn oxidizes_to(self, next: BlockKey<'_>) -> Result<Self, RegistrationError> {
        select!(CONTENT_OXIDATION, "oxidation");
        record(self.as_str(), NEXT, &[], Some(next))?;
        Ok(self)
    }

    /// Register a honeycomb transformation and its inverse axe operation.
    /// The waxed block must be a separate non-weathering block.
    pub fn waxable_as(self, waxed: BlockKey<'_>) -> Result<Self, RegistrationError> {
        select!(CONTENT_WAXING, "waxing");
        record(self.as_str(), WAX, &[], Some(waxed))?;
        Ok(self)
    }
}

impl ItemKey<'_> {
    /// Allow farmer villagers to compost this item. Configure a composter
    /// chance separately in the vanilla data pack.
    pub fn villager_compostable(self) -> Result<Self, RegistrationError> {
        select!(CONTENT_FARMER_COMPOST, "farmer_compost");
        record(self.as_str(), FARMER, &[], None)?;
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use RegistrationError::*;

    #[test]
    fn one_way_chains_and_ownership_are_checked_before_serializing() {
        let key = |id| BlockKey::parse(id).unwrap();
        let add = |id, next| record(id, NEXT, &[], Some(key(next)));
        assert_eq!(add("rf:a", "rf:b"), Err(OutsideInitializer));
        assert_eq!(
            initialize("rf", || {
                assert_eq!(add("rf:a", "rf:a"), Err(InvalidTableRule));
                assert_eq!(add("rf:a", "minecraft:b"), Err(ForeignNamespace));
                assert_eq!(add("other:a", "rf:b"), Err(ForeignNamespace));
                add("rf:a", "rf:b").unwrap();
                add("rf:b", "rf:c").unwrap();
                assert_eq!(add("rf:c", "rf:a"), Err(InvalidTableRule));
                assert_eq!(add("rf:a", "rf:d"), Err(Duplicate));
                assert_eq!(add("rf:d", "rf:c"), Err(Duplicate));
                record("rf:a", WAX, &[], Some(key("rf:d"))).unwrap();
                assert_eq!(add("rf:d", "rf:e"), Err(InvalidTableRule));
                assert_eq!(add("rf:c", "rf:d"), Err(InvalidTableRule));
                assert_eq!(
                    record("rf:f", WAX, &[], Some(key("rf:b"))),
                    Err(InvalidTableRule)
                );
                assert_eq!(
                    record("rf:d", WAX, &[], Some(key("rf:e"))),
                    Err(InvalidTableRule)
                );
                0
            }),
            0
        );
        let mut out = [0; 100];
        let size = take(&mut out);
        assert_eq!(
            &out[..size as usize],
            b"RFC2\0\x04rf:a\x03\0\x04rf:b\0\x04rf:b\x03\0\x04rf:c\0\x04rf:a\x04\0\x04rf:d"
        );
        assert_eq!(take(&mut out), -1);
    }

    #[test]
    fn duplicate_and_full_writes_preserve_the_last_accepted_record() {
        assert_eq!(
            initialize("rf", || {
                record("rf:a", FIRE, &[9, 40], None).unwrap();
                assert_eq!(record("rf:a", FIRE, &[1, 2], None), Err(Duplicate));
                assert_eq!(
                    record("rf:a", PATH, &vec![0; 65536], None),
                    Err(DescriptorFull)
                );
                record("rf:a", PATH, &[1, 0], None).unwrap();
                -1
            }),
            -1
        );
        assert_eq!(take(&mut [0; 50]), -1);
    }
}
