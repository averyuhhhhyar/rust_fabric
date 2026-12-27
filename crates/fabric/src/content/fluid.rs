//! Sided Fabric fluid storage. Amounts are droplets, not millibuckets. Lookups are
//! performed on demand and never keep a world or a JVM object alive. All world
//! access must happen on the server thread outside another storage transaction.
//!
//! ```no_run
//! use fabric::{content::{BlockEntity, fluid::{BUCKET, FluidTank}}, minecraft::Direction};
//! let tank = FluidTank::new(4 * BUCKET).unwrap().sides(&[Direction::Up, Direction::North]).unwrap();
//! let block = BlockEntity::new(0).fluid_tank(tank);
//! ```

pub use super::storage::Transfer;
use super::{
    ItemKey,
    lookup::LookupLevel,
    storage::{Action, Address, Kind},
};
use super::{RegistrationError, lookup::side_index};
use crate::{Result, minecraft::Direction, server::blocks::BlockPos};

use crate::minecraft::{InteractionHand, Player};
use jni::{JValue, errors::Error, jni_sig, jni_str, objects::Auto};

mod registry;
pub use registry::FluidType;
pub(super) use registry::initialize as initialize_fluids;
#[doc(hidden)]
pub use registry::take as custom_fluids;

mod item;
pub use item::ItemFluid;
pub(super) use item::initialize;
#[doc(hidden)]
pub use item::take as item_fluids;
pub(crate) use item::target;

/// One Minecraft bucket, in Fabric transfer units.
pub const BUCKET: u64 = 81_000;

/// Fixed capacity for one persistent tank per block entity.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FluidTank {
    pub(super) capacity: i64,
    pub(super) mask: u8,
}

impl FluidTank {
    /// Reject zero and values that cannot be represented by a Java long.
    pub const fn new(droplets: u64) -> Option<Self> {
        if droplets == 0 || droplets > i64::MAX as u64 {
            return None;
        }
        Some(Self {
            capacity: droplets as i64,
            mask: 0x3f,
        })
    }

    /// Expose only these faces. A lookup without a face accesses the full tank
    /// in accordance with FluidStorage.SIDED. An empty list permits only that lookup.
    pub fn sides(mut self, sides: &[Direction]) -> Option<Self> {
        self.mask = 0;
        for &side in sides {
            self.mask |= 1 << side_index(Some(side)).ok()?;
        }
        Some(self)
    }
}

/// A namespaced, component-free fluid. The bridge never substitutes a default
/// fluid for an unknown name and never strips metadata to match an extraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FluidKey<'a>(ItemKey<'a>);

impl<'a> FluidKey<'a> {
    pub fn parse(key: &'a str) -> std::result::Result<Self, RegistrationError> {
        ItemKey::parse(key).map(Self)
    }
    pub const fn as_str(self) -> &'a str {
        self.0.as_str()
    }
}

/// A single view in storage iteration order. Composite stores may expose
/// the same backing capacity through multiple views; do not sum capacities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FluidView {
    /// The namespaced base fluid, or None for a blank slot.
    pub fluid: Option<String>,
    /// Component-bearing variants cannot be transferred using a bare FluidKey.
    pub has_components: bool,
    pub amount: u64,
    pub capacity: u64,
}

/// An address, not a live handle. None denotes full access ignoring face restrictions.
#[derive(Debug, Clone, Copy)]
pub struct FluidPort {
    pub position: BlockPos,
    pub side: Option<Direction>,
}

impl FluidPort {
    pub const fn new(position: BlockPos, side: Option<Direction>) -> Self {
        Self { position, side }
    }

    /// None means no accessible storage at this loaded address. Empty views
    /// remain visible. Fail on invalid data or snapshots over 1 MiB.
    pub fn snapshot(self, level: &impl LookupLevel) -> Result<Option<Vec<FluidView>>> {
        if !fabric_bindings::CONTENT_FLUID_READ {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.fluid_read]__");
        }
        self.address()
            .snapshot(level, None, |fluid, has_components, amount, capacity| {
                FluidView {
                    fluid,
                    has_components,
                    amount,
                    capacity,
                }
            })
    }

    /// Insert up to `amount` droplets. None means absent storage. Zero means
    /// the storage was found but accepted nothing under the requested policy.
    pub fn insert(
        self,
        level: &impl LookupLevel,
        fluid: FluidKey<'_>,
        amount: u64,
        policy: Transfer,
    ) -> Result<Option<u64>> {
        if !fabric_bindings::CONTENT_FLUID_INSERT {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.fluids.insert.v1]__");
        }
        self.address()
            .update(level, fluid.as_str(), amount, policy, Action::Insert)
    }

    /// Extract only the named plain fluid, returning the amount transferred.
    /// Semantics for absent and refusing storage match insert.
    pub fn extract(
        self,
        level: &impl LookupLevel,
        fluid: FluidKey<'_>,
        amount: u64,
        policy: Transfer,
    ) -> Result<Option<u64>> {
        if !fabric_bindings::CONTENT_FLUID_EXTRACT {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.fluids.extract.v1]__");
        }
        self.address()
            .update(level, fluid.as_str(), amount, policy, Action::Extract)
    }

    /// Move a plain fluid between independent loaded storages inside one
    /// transaction. Both ends roll back on simulation or an incomplete exact
    /// request. Use distinct blocks without shared backing storage.
    pub fn move_to(
        self,
        level: &impl LookupLevel,
        to: Self,
        fluid: FluidKey<'_>,
        amount: u64,
        policy: Transfer,
    ) -> Result<Option<u64>> {
        if !fabric_bindings::CONTENT_FLUID_MOVE {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.fluids.move.v1]__");
        }
        self.address().update(
            level,
            fluid.as_str(),
            amount,
            policy,
            Action::Move(to.address()),
        )
    }

    /// Fill an item in the specified hand from this block using Fabric's
    /// item storage provider. The game selects the live container and the
    /// same transaction covers both ends. A simulated transfer changes neither.
    /// Use this on the server, outside any other open transaction.
    pub fn fill_hand(
        self,
        player: &Player<'_, '_>,
        hand: InteractionHand,
        fluid: FluidKey<'_>,
        amount: u64,
        policy: Transfer,
    ) -> Result<Option<u64>> {
        if !fabric_bindings::CONTENT_FLUID_FILL {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.fluids.fill.v1]__");
        }
        self.container(player, hand, fluid, amount, policy, true)
    }

    /// Drain a held item into this block. The player inventory and storage are
    /// consulted again on every call. A missing block or item provider returns
    /// None. A supported but refused exchange returns Some(0).
    pub fn drain_hand(
        self,
        player: &Player<'_, '_>,
        hand: InteractionHand,
        fluid: FluidKey<'_>,
        amount: u64,
        policy: Transfer,
    ) -> Result<Option<u64>> {
        if !fabric_bindings::CONTENT_FLUID_DRAIN {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.fluids.drain.v1]__");
        }
        self.container(player, hand, fluid, amount, policy, false)
    }

    fn container(
        self,
        player: &Player<'_, '_>,
        hand: InteractionHand,
        fluid: FluidKey<'_>,
        amount: u64,
        policy: Transfer,
        fill: bool,
    ) -> Result<Option<u64>> {
        if matches!(hand, InteractionHand::Unknown(_)) {
            return Err(Error::WrongObjectType);
        }
        let p = self.position;
        let face = side_index(self.side)?;
        let amount = i64::try_from(amount).map_err(|_| Error::WrongObjectType)?;
        player.with_java(|java, actor| {
            let key = Auto::new(java.env.new_string(fluid.as_str())?);
            let n = java
                .env
                .call_static_method(
                    java.bridge,
                    jni_str!("storageHand"),
                    jni_sig!("(Ljava/lang/Object;IIIIILjava/lang/String;JIZ)J"),
                    &[
                        JValue::Object(actor.as_ref()),
                        JValue::Int(p.x),
                        JValue::Int(p.y),
                        JValue::Int(p.z),
                        JValue::Int(face),
                        JValue::Int(hand.ordinal()),
                        JValue::Object(&key),
                        JValue::Long(amount),
                        JValue::Int(policy as i32),
                        JValue::Bool(fill),
                    ],
                )?
                .j()?;
            super::storage::moved(n, amount)
        })
    }

    fn address(self) -> Address {
        Address {
            position: self.position,
            side: self.side,
            kind: Kind::Fluid,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capacity_and_sides_are_checked_at_the_boundary() {
        assert!(FluidTank::new(0).is_none());
        assert!(FluidTank::new(1 << 63).is_none());
        let all = FluidTank::new(i64::MAX as u64).unwrap();
        assert_eq!(all.mask, 63);
        assert_eq!(all.sides(&[]).unwrap().mask, 0);
        assert_eq!(
            all.sides(&[Direction::Up, Direction::West, Direction::Up])
                .unwrap()
                .mask,
            18
        );
        assert!(all.sides(&[Direction::Unknown(2)]).is_none());
    }
}
