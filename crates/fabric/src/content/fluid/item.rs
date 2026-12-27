//! Declarations for Fabric's general combined item storage provider.
use super::{FluidKey, ItemKey, RegistrationError};
use crate::content::batch::Batch;

thread_local! {
    static DESCRIPTORS:Batch = const { Batch::new() };
}

pub(in crate::content) fn initialize(owner: &'static str, run: impl FnOnce() -> i32) -> i32 {
    let initialize = || Batch::initialize(&DESCRIPTORS, owner, b"RFC1", run);
    if fabric_bindings::ITEM_FLUID_PROVIDER.is_some() {
        crate::events::offers::initialize(initialize)
    } else {
        initialize()
    }
}

pub(crate) fn target(name: &str) -> Result<(), RegistrationError> {
    DESCRIPTORS.with(|batch| batch.push_item_target(name))
}

#[doc(hidden)]
pub fn take(out: &mut [u8]) -> i32 {
    DESCRIPTORS.with(|batch| batch.take(out))
}

/// A paired fill and drain rule, declared during common initialization.
/// Return this value from a `FluidStorage::GENERAL_COMBINED_PROVIDER`
/// listener. The adapter checks the live container before creating a Fabric
/// storage. No stack, transaction or JVM reference crosses into this value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub struct ItemFluid(i32);

impl ItemFluid {
    /// Map one plain empty item to one full item and back. Multiple rules may
    /// share an empty item. Each full item belongs to this mod and has exactly
    /// one rule. Use registration order to resolve overlapping listeners.
    /// Component-bearing stacks and fluids are declined to avoid stripping data.
    pub fn register(
        empty: ItemKey<'_>,
        full: ItemKey<'_>,
        fluid: FluidKey<'_>,
        droplets: u64,
    ) -> Result<Self, RegistrationError> {
        if !fabric_bindings::CONTENT_ITEM_FLUIDS {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.item_fluids]__");
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
        Self::declare(empty, full, fluid, droplets)
    }

    fn declare(
        empty: ItemKey<'_>,
        full: ItemKey<'_>,
        fluid: FluidKey<'_>,
        droplets: u64,
    ) -> Result<Self, RegistrationError> {
        if droplets == 0
            || droplets > i64::MAX as u64
            || empty == full
            || empty.as_str() == "minecraft:air"
            || fluid.as_str() == "minecraft:empty"
        {
            return Err(RegistrationError::InvalidItemFluid);
        }
        let fields = [empty.as_str(), fluid.as_str()];
        let mut tail = Vec::new();
        for field in fields {
            let len = u16::try_from(field.len()).map_err(|_| RegistrationError::DescriptorFull)?;
            tail.extend(len.to_be_bytes());
            tail.extend(field.as_bytes());
        }
        tail.extend(droplets.to_be_bytes());
        DESCRIPTORS
            .with(|batch| batch.push_record(full.as_str(), None, 0, &tail))
            .map(Self)
    }

    #[doc(hidden)]
    pub fn slot(self) -> i32 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_rule_slots_do_not_consume_invalid_registrations() {
        let empty = ItemKey::parse("minecraft:bowl").unwrap();
        let full = ItemKey::parse("amber:soup").unwrap();
        let second = ItemKey::parse("amber:juice").unwrap();
        let water = FluidKey::parse("minecraft:water").unwrap();
        let add = |key, n| ItemFluid::declare(empty, key, water, n);
        assert_eq!(add(full, 2), Err(RegistrationError::OutsideInitializer));
        assert_eq!(
            initialize("amber", || {
                assert_eq!(add(full, 0), Err(RegistrationError::InvalidItemFluid));
                assert_eq!(
                    add(full, u64::MAX),
                    Err(RegistrationError::InvalidItemFluid)
                );
                assert_eq!(add(empty, 1), Err(RegistrationError::InvalidItemFluid));
                assert_eq!(
                    add(ItemKey::parse("other:tea").unwrap(), 5),
                    Err(RegistrationError::ForeignNamespace)
                );
                assert_eq!(add(full, 1).unwrap().slot(), 0);
                assert_eq!(add(full, 2), Err(RegistrationError::Duplicate));
                super::target("minecraft:bowl").unwrap();
                assert_eq!(add(second, 3).unwrap().slot(), 1);
                0
            }),
            0
        );
        let mut out = [0; 256];
        assert_eq!(take(&mut out[..2]), -1);
        let len = take(&mut out);
        assert_eq!(&out[..4], b"RFC1");
        assert_eq!(&out[len as usize - 8..len as usize], &3_u64.to_be_bytes());
        assert_eq!(take(&mut out), -1);
    }
}
