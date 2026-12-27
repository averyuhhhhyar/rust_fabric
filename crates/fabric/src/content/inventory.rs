//! Sided item storage on the server. One call uses one transaction.
//! Use [InventoryPort::move_to] instead of coordinating two independent
//! calls to [InventoryPort::extract] and [InventoryPort::insert].
//!
//! ```no_run
//! use fabric::content::{ItemKey, inventory::{InventoryPort,Transfer},lookup::LookupLevel};
//! use fabric::{server::blocks::BlockPos,minecraft::Direction};
//!
//! fn route(level:&impl LookupLevel,src:BlockPos,dst:BlockPos)->fabric::Result<Option<u64>>{
//!     let source=InventoryPort::new(src,Some(Direction::Down));
//!     let dest=InventoryPort::new(dst,Some(Direction::Up));
//!     let stone=ItemKey::parse("minecraft:stone").unwrap();
//!     source.move_to(level,dest,stone,16,Transfer::Exact)
//! }
//! ```

pub use super::storage::Transfer;
use super::{
    ItemKey,
    lookup::LookupLevel,
    storage::{Action, Address, Kind},
};
use crate::{Result, minecraft::Direction, server::blocks::BlockPos};

/// A fixed slotted inventory exposed through Fabric ItemStorage.SIDED.
/// Individual item stack limits still apply, including stack-specific components.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemStore {
    pub(super) slots: u8,
    pub(super) limit: u8,
    pub(super) mask: u8,
}
impl ItemStore {
    /// One to 54 slots. A slot holds at most 99 items, subject to the item's own limit.
    pub const fn new(slots: u8, limit: u8) -> Option<Self> {
        if slots == 0 || slots > 54 || limit == 0 || limit > 99 {
            return None;
        }
        Some(Self {
            slots,
            limit,
            mask: 63,
        })
    }

    /// Expose these faces plus unsided access. Use an empty slice for unsided access only.
    pub fn sides(mut self, sides: &[Direction]) -> Option<Self> {
        self.mask = 0;
        for &side in sides {
            self.mask |= 1 << super::lookup::side_index(Some(side)).ok()?;
        }
        Some(self)
    }
}

/// One exposed view, in storage iteration order. Multiple views can share a
/// backing inventory. A missing item identifies a blank view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemView {
    pub item: Option<String>,
    /// A plain ItemKey never matches a variant with a component patch.
    pub has_components: bool,
    pub amount: u64,
    pub capacity: u64,
}
/// An address, not a live handle. None denotes full access ignoring face restrictions.
#[derive(Debug, Clone, Copy)]
pub struct InventoryPort {
    pub position: BlockPos,
    pub side: Option<Direction>,
}

impl InventoryPort {
    pub const fn new(position: BlockPos, side: Option<Direction>) -> Self {
        Self { position, side }
    }

    /// None means no accessible storage at this loaded address. Empty views
    /// remain visible. Fail on invalid data or snapshots over 1 MiB.
    pub fn snapshot(self, level: &impl LookupLevel) -> Result<Option<Vec<ItemView>>> {
        if !fabric_bindings::CONTENT_INVENTORY_READ {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.inventory_read]__");
        }
        self.address()
            .snapshot(level, None, |item, has_components, amount, capacity| {
                ItemView {
                    item,
                    has_components,
                    amount,
                    capacity,
                }
            })
    }

    /// Insert up to `amount` items. None means absent storage. Zero means
    /// the storage was found but accepted nothing under the requested policy.
    pub fn insert(
        self,
        level: &impl LookupLevel,
        item: ItemKey<'_>,
        amount: u64,
        policy: Transfer,
    ) -> Result<Option<u64>> {
        if !fabric_bindings::CONTENT_INVENTORY_INSERT {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.inventory.insert.v1]__");
        }
        self.address()
            .update(level, item.as_str(), amount, policy, Action::Insert)
    }

    /// Extract only the named plain item, returning the amount transferred.
    /// Semantics for absent and refusing storage match insert.
    pub fn extract(
        self,
        level: &impl LookupLevel,
        item: ItemKey<'_>,
        amount: u64,
        policy: Transfer,
    ) -> Result<Option<u64>> {
        if !fabric_bindings::CONTENT_INVENTORY_EXTRACT {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.inventory.extract.v1]__");
        }
        self.address()
            .update(level, item.as_str(), amount, policy, Action::Extract)
    }

    /// Move a plain item between independent loaded storages inside one
    /// transaction. Both ends roll back on simulation or an incomplete exact
    /// request. Use distinct blocks without shared backing storage.
    pub fn move_to(
        self,
        level: &impl LookupLevel,
        to: Self,
        item: ItemKey<'_>,
        amount: u64,
        policy: Transfer,
    ) -> Result<Option<u64>> {
        if !fabric_bindings::CONTENT_INVENTORY_MOVE {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.inventory.move.v1]__");
        }
        self.address().update(
            level,
            item.as_str(),
            amount,
            policy,
            Action::Move(to.address()),
        )
    }

    fn address(self) -> Address {
        Address {
            position: self.position,
            side: self.side,
            kind: Kind::Item,
        }
    }
}
