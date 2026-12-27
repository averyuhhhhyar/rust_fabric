//! Persistent, single-resource block storage for mod-defined units.
//!
//! The resource key names both the transferred identifier and the sided
//! lookup. For `amber:charge`, Java mods use a `BlockApiLookup<Storage<Identifier>,
//! Direction>` named `amber:rustfabric_resource/charge`. A missing face requests
//! unsided access. The provider accepts only `amber:charge`.
//!
//! ```no_run
//! use fabric::content::{BlockEntity, resource::{ResourceKey, ResourceTank}};
//! use fabric::minecraft::Direction;
//! let charge = ResourceKey::parse("amber:charge").unwrap();
//! let tank = ResourceTank::new(charge, 10_000).unwrap().sides(&[Direction::Up]).unwrap();
//! let entity = BlockEntity::new(0).resource_tank(tank);
//! ```

pub use super::storage::Transfer;
use super::{
    ItemKey, RegistrationError,
    lookup::{LookupLevel, side_index},
    storage::{Action, Address, Kind},
};
use crate::{Result, minecraft::Direction, server::blocks::BlockPos};

/// A namespaced identifier independent of the item and fluid registries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceKey<'a>(ItemKey<'a>);

impl<'a> ResourceKey<'a> {
    pub fn parse(key: &'a str) -> std::result::Result<Self, RegistrationError> {
        if key.len() > u16::MAX as usize || key == "rustfabric:empty" {
            return Err(RegistrationError::InvalidKey);
        }
        ItemKey::parse(key).map(Self)
    }

    pub const fn as_str(self) -> &'a str {
        self.0.as_str()
    }
}

/// One kind of resource, in whole units, per placed block.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceTank {
    pub(super) key: ResourceKey<'static>,
    pub(super) capacity: i64,
    pub(super) mask: u8,
}

impl ResourceTank {
    /// The provider publishes its own key inside the registering mod's namespace.
    pub const fn new(key: ResourceKey<'static>, capacity: u64) -> Option<Self> {
        if capacity == 0 || capacity > i64::MAX as u64 {
            return None;
        }
        Some(Self {
            key,
            capacity: capacity as i64,
            mask: 0x3f,
        })
    }

    /// Allow these faces plus unsided lookups. An empty list permits only unsided access.
    pub fn sides(mut self, sides: &[Direction]) -> Option<Self> {
        self.mask = 0;
        for &side in sides {
            self.mask |= 1 << side_index(Some(side)).ok()?;
        }
        Some(self)
    }
}

/// Owned result for one exposed view. Views can overlap, so their amounts
/// need not sum to the total available across the whole storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceView {
    pub resource: Option<String>,
    pub amount: u64,
    pub capacity: u64,
}

/// A resource channel and address. Each call resolves the current storage
/// on the server thread. A missing or unloaded provider returns `Ok(None)`.
#[derive(Debug, Clone, Copy)]
pub struct ResourcePort<'a> {
    pub key: ResourceKey<'a>,
    pub position: BlockPos,
    pub side: Option<Direction>,
}

impl<'a> ResourcePort<'a> {
    pub const fn new(key: ResourceKey<'a>, position: BlockPos, side: Option<Direction>) -> Self {
        Self {
            key,
            position,
            side,
        }
    }

    fn address(self) -> Address {
        Address {
            position: self.position,
            side: self.side,
            kind: Kind::Resource,
        }
    }

    /// Read all exposed views in provider order without retaining any handles.
    pub fn snapshot(self, level: &impl LookupLevel) -> Result<Option<Vec<ResourceView>>> {
        if !fabric_bindings::CONTENT_RESOURCE_READ {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.resource_read]__");
        }
        self.address().snapshot(
            level,
            Some(self.key.as_str()),
            |resource, _, amount, capacity| ResourceView {
                resource,
                amount,
                capacity,
            },
        )
    }

    /// Insert only this channel's resource, returning the accepted amount.
    pub fn insert(
        self,
        level: &impl LookupLevel,
        units: u64,
        policy: Transfer,
    ) -> Result<Option<u64>> {
        if !fabric_bindings::CONTENT_RESOURCE_INSERT {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.resources.insert.v1]__");
        }
        self.address()
            .update(level, self.key.as_str(), units, policy, Action::Insert)
    }

    /// Extract units of this resource under one outer transaction.
    pub fn extract(
        self,
        level: &impl LookupLevel,
        units: u64,
        policy: Transfer,
    ) -> Result<Option<u64>> {
        if !fabric_bindings::CONTENT_RESOURCE_EXTRACT {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.resources.extract.v1]__");
        }
        self.address()
            .update(level, self.key.as_str(), units, policy, Action::Extract)
    }

    /// Move units between disjoint stores on the same channel, atomically.
    pub fn move_to(
        self,
        level: &impl LookupLevel,
        to: Self,
        units: u64,
        policy: Transfer,
    ) -> Result<Option<u64>> {
        if !fabric_bindings::CONTENT_RESOURCE_MOVE {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.resources.move.v1]__");
        }
        if self.key != to.key {
            return Err(jni::errors::Error::WrongObjectType);
        }
        self.address().update(
            level,
            self.key.as_str(),
            units,
            policy,
            Action::Move(to.address()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channels_are_bounded_and_blank_is_reserved() {
        let key = ResourceKey::parse("amber:charge").unwrap();
        assert!(ResourceKey::parse("rustfabric:empty").is_err());
        assert!(ResourceKey::parse(&"x".repeat(65_536)).is_err());
        assert!(ResourceTank::new(key, 0).is_none());
        assert!(ResourceTank::new(key, i64::MAX as u64 + 1).is_none());
        let tank = ResourceTank::new(key, i64::MAX as u64).unwrap();
        assert_eq!(tank.mask, 63);
        assert_eq!(tank.sides(&[]).unwrap().mask, 0);
        assert_eq!(tank.sides(&[Direction::Up, Direction::Up]).unwrap().mask, 2);
    }
}
