//! Server-owned block entity data. Every tick receives primitive values and
//! returns the next saved value. No JNI local or world reference is retained.

/// Initial data and optional server tick for a [super::Block].
///
/// ```no_run
/// use fabric::content::{Block,BlockEntity,BlockKey,RegistrationError};
///
/// fn counter() -> Result<(), RegistrationError> {
///     let counter = BlockEntity::new(0).server_tick(|tick| tick.data.wrapping_add(1));
///     BlockKey::parse("amber:counter")?.register(Block::new().block_entity(counter))?;
///     Ok(())
/// }
/// ```
#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct BlockEntity {
    pub(super) render: bool,
    pub(super) initial: i32,
    pub(super) items: Option<super::inventory::ItemStore>,
    pub(super) resource: Option<super::resource::ResourceTank>,
    pub(super) tank: Option<super::fluid::FluidTank>,
    pub(super) tick: Option<fn(BlockTick) -> i32>,
}

/// An immutable snapshot of one server-side block entity at tick time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockTick {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub game_time: i64,
    pub data: i32,
}

impl BlockEntity {
    /// Set the initial signed value. Loading a saved value supersedes it.
    pub const fn new(initial: i32) -> Self {
        Self {
            render: false,
            initial,
            tank: None,
            items: None,
            resource: None,
            tick: None,
        }
    }

    /// Share this block entity's signed integer as immutable Fabric render data.
    ///
    /// Sends its initial value and later changes to tracking clients. Treat the
    /// entire integer as public. Inventory and tank contents are excluded.
    /// A ticking entity that changes this value every tick also requests an
    /// update every tick. Prefer values that only change when appearance does.
    pub fn publish_render_data(mut self) -> Self {
        if !fabric_bindings::CONTENT_RENDER_DATA {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.render_data]__");
        }
        self.render = true;
        self
    }

    /// Attach a sided inventory to the block. Saved items survive chunk reloads.
    /// Normal replacement drops its contents when Minecraft runs removal effects.
    pub fn item_store(mut self, store: super::inventory::ItemStore) -> Self {
        if !fabric_bindings::CONTENT_ITEM_STORE {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.item_store]__");
            std::hint::black_box(&store);
        }
        self.items = Some(store);
        self
    }

    /// Install one persistent resource channel alongside any fluid tank.
    pub fn resource_tank(mut self, tank: super::resource::ResourceTank) -> Self {
        if !fabric_bindings::CONTENT_RESOURCE_TANK {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.resource_tank]__");
            std::hint::black_box(&tank);
        }
        self.resource = Some(tank);
        self
    }

    /// Attach one sided, persisted fluid tank per placed block. The provider
    /// participates in Fabric transactions and rejects stale handles.
    pub fn fluid_tank(mut self, tank: super::fluid::FluidTank) -> Self {
        if !fabric_bindings::CONTENT_FLUID_TANK {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.fluid_tank]__");
            std::hint::black_box(&tank);
        }
        self.tank = Some(tank);
        self
    }

    /// Advance this instance on each server tick in a ticking chunk.
    /// Return unchanged data to avoid marking a clean block entity dirty.
    pub fn server_tick(mut self, handler: fn(BlockTick) -> i32) -> Self {
        if !fabric_bindings::CONTENT_BLOCK_TICK {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.block_tick]__");
            std::hint::black_box(handler);
        }
        self.tick = Some(handler);
        self
    }
}

fabric_bindings::if_content_block_tick! {
    #[doc(hidden)]
    pub fn tick_block(slot:i32,x:i32,y:i32,z:i32,game_time:i64,data:i32)->i64 {
        let Some(callback)=super::block::HANDLERS.get().and_then(|h|h.ticks.get(slot as usize)) else {
            return 0;
        };
        let next=callback(BlockTick{x,y,z,game_time,data});
        // Every i32 is a valid stored value. Bit 32 distinguishes success.
        (1i64 << 32) | i64::from(next as u32)
    }
}
