use super::{Item, ItemKey, RegistrationError};
use std::{cell::RefCell, collections::BTreeSet};

use crate::minecraft::{BlockPos, InteractionResult, Level, Player};

/// Server-only default block interaction. All three live views are confined
/// to the game thread and expire before the handler returns.
pub type BlockUse = for<'frame, 'local> fn(
    &Player<'frame, 'local>,
    &Level<'frame, 'local>,
    &BlockPos<'frame, 'local>,
) -> crate::Result<InteractionResult>;

/// A namespaced block ID, independent of the item registry.
///
/// ```no_run
/// use fabric::content::{Block, BlockKey, BlockSound, CreativeTab, Item, RegistrationError};
///
/// fn register() -> Result<(), RegistrationError> {
///     let brick = BlockKey::parse("amber:brick")?.register(
///         Block::new().strength(2.0, 6.0).light(8).sound(BlockSound::Stone),
///     )?;
///     brick.register_item(|| Item::new().creative_tab(CreativeTab::BUILDING_BLOCKS))?;
///     Ok(())
/// }
/// ```
///
/// Register from the common initializer. Supply blockstate and model resources,
/// an optional item definition and any desired loot table in your mod.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BlockKey<'a>(ItemKey<'a>);

impl<'a> BlockKey<'a> {
    pub fn parse(id: &'a str) -> Result<Self, RegistrationError> {
        ItemKey::parse(id).map(Self)
    }

    pub const fn as_str(self) -> &'a str {
        self.0.as_str()
    }

    /// Register the block without implicitly creating an item or a creative entry.
    pub fn register(self, block: Block) -> Result<Self, RegistrationError> {
        if !fabric_bindings::CONTENT_BLOCKS {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.blocks]__");
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
        register(self, block)?;
        Ok(self)
    }

    /// Register a vanilla BlockItem using this key in the item registry.
    /// The block must already be declared by the current common initializer.
    /// The item's name comes from the block. The game owns its placement logic.
    pub fn register_item(
        self,
        factory: impl FnOnce() -> Item,
    ) -> Result<ItemKey<'a>, RegistrationError> {
        if !fabric_bindings::CONTENT_BLOCK_ITEM {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.block_item]__");
            std::hint::black_box(&factory as &dyn FnOnce() -> Item);
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
        register_item(self, factory)
    }
}

/// A [block!](crate::content::block!) declaration with a mining requirement.
/// Registering the declaration enables the vanilla harvest check. The returned
/// key supports the same block item registration as an ordinary [BlockKey].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MineableBlockKey<'a>(BlockKey<'a>);

impl<'a> MineableBlockKey<'a> {
    #[doc(hidden)]
    pub const fn from_key(key: BlockKey<'a>) -> Self {
        Self(key)
    }

    pub const fn as_str(self) -> &'a str {
        self.0.as_str()
    }

    /// Apply the required tool check before registration.
    pub fn register(self, block: Block) -> Result<BlockKey<'a>, RegistrationError> {
        self.0.register(block.requires_correct_tool())
    }
}

/// Vanilla sound sets used by placement, footsteps, breaking and landing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum BlockSound {
    Stone = 1,
    Wood = 2,
    Gravel = 3,
    Grass = 4,
    Metal = 5,
    Glass = 6,
    Wool = 7,
    Sand = 8,
}

/// A Minecraft block. By default it has a single state. Omitted properties preserve vanilla defaults.
#[derive(Clone, Copy, Debug, Default)]
#[must_use]
pub struct Block {
    fire: bool,
    entity: Option<super::BlockEntity>,
    age: Option<super::tables::CopperAge>,
    switch: Option<BlockSwitch>,
    on_use: Option<BlockUse>,
    strength: Option<(f32, f32)>,
    light: u8,
    sound: Option<BlockSound>,
    requires_tool: bool,
    no_collision: bool,
    no_occlusion: bool,
}

impl Block {
    pub const fn new() -> Self {
        Self {
            fire: false,
            entity: None,
            age: None,
            switch: None,
            on_use: None,
            strength: None,
            light: 0,
            sound: None,
            requires_tool: false,
            no_collision: false,
            no_occlusion: false,
        }
    }

    /// Nonnegative destroy time and blast resistance. A destroy time of -1 is unbreakable.
    pub const fn strength(mut self, destroy_time: f32, blast_resistance: f32) -> Self {
        self.strength = Some((destroy_time, blast_resistance));
        self
    }

    /// Fixed light emission in 0..=15.
    pub const fn light(mut self, level: u8) -> Self {
        self.light = level;
        self
    }

    pub const fn sound(mut self, sound: BlockSound) -> Self {
        self.sound = Some(sound);
        self
    }

    /// Enable the game harvest check for hand-authored tool tags.
    pub const fn requires_correct_tool(mut self) -> Self {
        self.requires_tool = true;
        self
    }

    /// Remove collision and occlusion together, matching Minecraft's noCollision.
    pub const fn no_collision(mut self) -> Self {
        self.no_collision = true;
        self
    }

    /// Disable occlusion without changing the collision shape.
    pub const fn no_occlusion(mut self) -> Self {
        self.no_occlusion = true;
        self
    }

    /// Attach persistent state under the same registry name as the block.
    /// Each placed block gets its own instance, including on chunk reload.
    pub fn block_entity(mut self, entity: super::BlockEntity) -> Self {
        if !fabric_bindings::CONTENT_BLOCK_ENTITY {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.block_entity]__");
            std::hint::black_box(&entity);
        }
        self.entity = Some(entity);
        self
    }

    /// Handle vanilla block use without an item (`useWithoutItem`), including
    /// when held-item interaction requests the default action. The client
    /// keeps vanilla prediction. Only the owning server thread enters Rust.
    pub fn on_use(mut self, handler: BlockUse) -> Self {
        if !fabric_bindings::CONTENT_BLOCK_USE {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.block_use]__");
            std::hint::black_box(handler);
        }
        self.on_use = Some(handler);
        self
    }

    /// Use the game's weathering copper full-block implementation. Link
    /// successive ages with [BlockKey::oxidizes_to]. The last stage stops
    /// ticking automatically. Incompatible with switches, use handlers and
    /// block entities. For waxed variants use an ordinary block.
    pub fn weathering(mut self, age: super::tables::CopperAge) -> Self {
        if !fabric_bindings::CONTENT_WEATHERING {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.weathering]__");
            std::hint::black_box(age);
        }
        self.age = Some(age);
        self
    }

    /// Add horizontal `facing` and boolean `lit` properties. Placement faces the
    /// player. The callback runs on server use and chooses the next light state.
    /// [Self::light] applies only when lit. New blocks start unlit.
    ///
    /// Supply blockstate assets for the eight variants. This mode cannot be
    /// combined with [Self::block_entity] or [Self::on_use].
    ///
    /// ```no_run
    /// use fabric::content::{Block, BlockKey, RegistrationError};
    /// fn register() -> Result<(), RegistrationError> {
    ///     let lamp = Block::new().light(12).switchable(|state| Some(!state.lit));
    ///     BlockKey::parse("amber:lamp")?.register(lamp)?;
    ///     Ok(())
    /// }
    /// ```
    pub fn switchable(mut self, handler: BlockSwitch) -> Self {
        if !fabric_bindings::CONTENT_BLOCK_SWITCH {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.blocks.switch.v1]__");
            std::hint::black_box(handler);
        }
        self.switch = Some(handler);
        self
    }

    pub(super) fn fire(mut self) -> Self {
        self.fire = true;
        self
    }

    fn validate(self) -> Result<(), RegistrationError> {
        if self.fire
            && (self.entity.is_some()
                || self.age.is_some()
                || self.switch.is_some()
                || self.on_use.is_some())
        {
            return Err(RegistrationError::IncompatibleFireBlock);
        }
        if self.age.is_some()
            && (self.switch.is_some() || self.on_use.is_some() || self.entity.is_some())
        {
            return Err(RegistrationError::IncompatibleWeathering);
        }
        if self.switch.is_some() && (self.entity.is_some() || self.on_use.is_some()) {
            return Err(RegistrationError::IncompatibleSwitch);
        }
        if self.light > 15
            || self.strength.is_some_and(|(time, resistance)| {
                !time.is_finite()
                    || (time < 0.0 && time != -1.0)
                    || !resistance.is_finite()
                    || resistance < 0.0
            })
        {
            return Err(RegistrationError::InvalidBlockSettings);
        }
        Ok(())
    }
}

/// The current state of one horizontally placed, switchable block.
/// This snapshot contains no references to the game world.
#[derive(Clone, Copy, Debug)]
pub struct SwitchState {
    pub position: crate::server::blocks::BlockPos,
    pub facing: crate::minecraft::Direction,
    pub lit: bool,
}

/// Decide the next light state. Return `None` to pass the interaction through.
pub type BlockSwitch = fn(SwitchState) -> Option<bool>;

fabric_bindings::if_content_block_switch! {
    #[doc(hidden)]
    pub fn switch_block(slot:i32,x:i32,y:i32,z:i32,facing:i32,lit:i32)->i32 {
        let Some(callback) = HANDLERS.get().and_then(|table| table.switches.get(slot as usize)) else {
            return -1;
        };
        decide_switch(*callback, x, y, z, facing, lit)
    }

    fn decide_switch(callback: BlockSwitch, x:i32, y:i32, z:i32, facing:i32, lit:i32) -> i32 {
        use crate::minecraft::Direction;
        let facing = Direction::from_ordinal(facing);
        if !matches!(facing, Direction::North | Direction::East | Direction::South | Direction::West)
            || !matches!(lit, 0 | 1)
        {
            return -1;
        }
        let state = SwitchState {
            position: crate::server::blocks::BlockPos::new(x, y, z),
            facing,
            lit: lit != 0,
        };
        match callback(state) {
            None => 0,
            Some(false) => 1,
            Some(true) => 2,
        }
    }

    #[test]
    fn switch_distinguishes_no_decision_from_unlit_and_rejects_vertical_faces() {
        use crate::minecraft::Direction;
        let off = |state: SwitchState| Some(!state.lit);
        for side in [Direction::North, Direction::East, Direction::South, Direction::West] {
            assert_eq!(decide_switch(off, 0, 1, 2, side.ordinal(), 1), 1);
            assert_eq!(decide_switch(off, 0, 1, 2, side.ordinal(), 0), 2);
            assert_eq!(decide_switch(|_| None, 0, 1, 2, side.ordinal(), 1), 0);
            assert_eq!(decide_switch(|_| unreachable!(), 0, 1, 2, side.ordinal(), 2), -1);
        }
        for y in [Direction::Up, Direction::Down, Direction::Unknown(-1)] {
            assert_eq!(decide_switch(|_| unreachable!(), 0, 1, 2, y.ordinal(), 1), -1);
        }
    }
}

#[derive(Default)]
pub(super) struct Handlers {
    switches: Vec<BlockSwitch>,
    uses: Vec<BlockUse>,
    pub ticks: Vec<fn(super::BlockTick) -> i32>,
}

// One immutable table per mod. Publish actions and tick callbacks together.
pub(super) static HANDLERS: std::sync::OnceLock<Handlers> = std::sync::OnceLock::new();

fabric_bindings::if_content_block_use! {
    #[doc(hidden)]
    pub fn use_block<'local>(
        java:&mut crate::java::Java<'_, 'local>,
        slot:i32,
        player:crate::java::JObject<'local>,
        level:crate::java::JObject<'local>,
        position:crate::java::JObject<'local>,
    )->crate::Result<i32>{
        use fabric_bindings::{Context,raw};
        let action=HANDLERS.get().and_then(|table|table.uses.get(slot as usize))
            .ok_or(crate::FabricError::WrongObjectType)?;
        if player.is_null() || level.is_null() || position.is_null() {
            return Err(crate::FabricError::NullPtr("block use"));
        }
        let player=java.env.cast_local::<raw::Player>(player)?;
        let level=java.env.cast_local::<raw::Level>(level)?;
        let position=java.env.cast_local::<raw::BlockPos>(position)?;
        let bridge=java.env.new_local_ref(java.bridge)?;
        let frame=Context::new(java.env,bridge,false);
        let player=Player::new(&frame,player);
        let level=Level::new(&frame,level);
        let position=BlockPos::new(&frame,position);
        Ok(action(&player,&level,&position)? as i32)
    }
}

struct Batch {
    handlers: Handlers,
    owner: &'static str,
    names: BTreeSet<Box<str>>,
    bytes: Vec<u8>,
}

enum Phase {
    Closed,
    Registering(Batch),
    Ready(Batch),
}

thread_local! {
    static PHASE:RefCell<Phase>=const {RefCell::new(Phase::Closed)};
}

pub(super) fn initialize(owner: &'static str, run: impl FnOnce() -> i32) -> i32 {
    if !PHASE.with_borrow(|phase| matches!(phase, Phase::Closed)) {
        return -2;
    }
    PHASE.set(Phase::Registering(Batch {
        handlers: Handlers::default(),
        owner,
        names: BTreeSet::new(),
        bytes: b"RFB1".to_vec(),
    }));
    let status = run();
    let Phase::Registering(batch) = PHASE.replace(Phase::Closed) else {
        return -2;
    };
    if status >= 0 {
        PHASE.set(Phase::Ready(batch));
    }
    status
}

fn register(key: BlockKey<'_>, block: Block) -> Result<(), RegistrationError> {
    PHASE.with_borrow_mut(|phase| {
        let Phase::Registering(batch) = phase else {
            return Err(RegistrationError::OutsideInitializer);
        };
        let name = key.as_str();
        if !name
            .strip_prefix(batch.owner)
            .is_some_and(|s| s.starts_with(':'))
        {
            return Err(RegistrationError::ForeignNamespace);
        }
        block.validate()?;
        // u16 key length, ASCII key, flags, light, sound and optional strength and entity data.
        let tank = block.entity.and_then(|entity| entity.tank);
        let resource = block.entity.and_then(|entity| entity.resource);
        if resource.is_some_and(|tank| {
            tank.key.as_str().split_once(':').map(|(ns, _)| ns) != Some(batch.owner)
        }) {
            return Err(RegistrationError::ForeignNamespace);
        }
        let store = block.entity.and_then(|entity| entity.items);
        let fixed = 5
            + usize::from(store.is_some()) * 3
            + resource.map_or(0, |tank| 11 + tank.key.as_str().len())
            + usize::from(block.age.is_some())
            + usize::from(block.strength.is_some()) * 8
            + usize::from(block.entity.is_some()) * 4
            + usize::from(tank.is_some()) * 9;
        if name.len() > (1_usize << 16).saturating_sub(batch.bytes.len() + fixed) {
            return Err(RegistrationError::DescriptorFull);
        }
        if !batch.names.insert(name.into()) {
            return Err(RegistrationError::Duplicate);
        }
        batch.bytes.extend((name.len() as u16).to_be_bytes());
        batch.bytes.extend_from_slice(name.as_bytes());
        let flags = u8::from(block.strength.is_some())
            | (u8::from(block.requires_tool) << 1)
            | (u8::from(block.no_collision) << 2)
            | (u8::from(block.no_occlusion) << 3)
            | (u8::from(block.on_use.is_some()) << 4)
            | (u8::from(block.entity.is_some()) << 5)
            | (u8::from(block.entity.is_some_and(|entity| entity.tick.is_some())) << 6)
            | (u8::from(tank.is_some()) << 7);
        if let Some(handler) = block.switch {
            batch.handlers.switches.push(handler);
        }
        if let Some(handler) = block.on_use {
            batch.handlers.uses.push(handler);
        }
        // The high nibble of the light byte extends the eight option bits.
        let light = block.light
            | (u8::from(resource.is_some()) << 4)
            | (u8::from(store.is_some()) << 5)
            | (u8::from(block.switch.is_some()) << 6)
            | (u8::from(block.age.is_some()) << 7);
        // RFB1 sound byte: bit 7 fire, bit 6 public render data, bits 4 and 5 reserved.
        let sound = block.sound.map_or(0, |s| s as u8)
            | (u8::from(block.fire) << 7)
            | (u8::from(block.entity.is_some_and(|entity| entity.render)) << 6);
        batch.bytes.extend([flags, light, sound]);
        if let Some(age) = block.age {
            batch.bytes.push(age as u8);
        }
        if let Some((time, resistance)) = block.strength {
            batch.bytes.extend(time.to_be_bytes());
            batch.bytes.extend(resistance.to_be_bytes());
        }
        if let Some(entity) = block.entity {
            batch.bytes.extend(entity.initial.to_be_bytes());
            if let Some(tank) = tank {
                batch.bytes.extend(tank.capacity.to_be_bytes());
                batch.bytes.push(tank.mask);
            }
            if let Some(tank) = resource {
                let key = tank.key.as_str();
                batch.bytes.extend((key.len() as u16).to_be_bytes());
                batch.bytes.extend_from_slice(key.as_bytes());
                batch.bytes.extend(tank.capacity.to_be_bytes());
                batch.bytes.push(tank.mask);
            }
            if let Some(store) = store {
                batch.bytes.extend([store.slots, store.limit, store.mask]);
            }
            if let Some(tick) = entity.tick {
                batch.handlers.ticks.push(tick);
            }
        }
        Ok(())
    })
}

pub(super) fn require_declared(key: BlockKey<'_>) -> Result<(), RegistrationError> {
    PHASE.with_borrow(|phase| match phase {
        Phase::Registering(batch) if batch.names.contains(key.as_str()) => Ok(()),
        Phase::Registering(_) => Err(RegistrationError::UnregisteredBlock),
        _ => Err(RegistrationError::OutsideInitializer),
    })
}

fn register_item<'a>(
    key: BlockKey<'a>,
    factory: impl FnOnce() -> Item,
) -> Result<ItemKey<'a>, RegistrationError> {
    require_declared(key)?;
    // Release the block borrow before running the user's item factory.
    super::phase::register(key.0, || Item {
        block_item: true,
        ..factory()
    })?;
    Ok(key.0)
}

pub(super) fn take(out: &mut [u8]) -> i32 {
    PHASE.with_borrow_mut(|phase| {
        let Phase::Ready(batch) = phase else {
            return -1;
        };
        let len = batch.bytes.len();
        let Some(dst) = out.get_mut(..len) else {
            return -1;
        };
        if (!batch.handlers.switches.is_empty()
            || !batch.handlers.uses.is_empty()
            || !batch.handlers.ticks.is_empty())
            && HANDLERS.set(std::mem::take(&mut batch.handlers)).is_err()
        {
            *phase = Phase::Closed;
            return -1;
        }
        dst.copy_from_slice(&batch.bytes);
        *phase = Phase::Closed;
        len as i32
    })
}

#[cfg(test)]
mod tests {
    use super::super::{CreativeTab, phase};
    use super::*;

    #[test]
    fn invalid_settings_leave_both_registries_untouched() {
        assert_eq!(
            BlockKey::parse("a:../x"),
            Err(RegistrationError::InvalidKey)
        );
        let key = BlockKey::parse("a:b").unwrap();
        assert_eq!(
            register(key, Block::new()),
            Err(RegistrationError::OutsideInitializer)
        );
        assert_eq!(
            initialize("a", || {
                assert_eq!(initialize("a", || 0), -2);
                assert_eq!(
                    register_item(key, || unreachable!()),
                    Err(RegistrationError::UnregisteredBlock)
                );
                assert_eq!(
                    register(BlockKey::parse("aa:b").unwrap(), Block::new()),
                    Err(RegistrationError::ForeignNamespace)
                );
                for bad in [
                    Block::new().light(16),
                    Block::new().strength(f32::NAN, 0.),
                    Block::new().strength(-0.5, 0.),
                    Block::new().strength(1., -0.1),
                    Block::new().strength(0., f32::INFINITY),
                ] {
                    assert_eq!(
                        register(key, bad),
                        Err(RegistrationError::InvalidBlockSettings)
                    );
                }
                register(key, Block::new()).unwrap();
                assert_eq!(
                    register(key, Block::new()),
                    Err(RegistrationError::Duplicate)
                );
                assert_eq!(
                    std::thread::spawn(move || register(key, Block::new()))
                        .join()
                        .unwrap(),
                    Err(RegistrationError::OutsideInitializer)
                );
                -2
            }),
            -2
        );
        assert_eq!(take(&mut [0; 32]), -1);
    }

    #[test]
    fn bounded_item_slots_keep_their_declaration_order() {
        use super::super::inventory::ItemStore;
        for (slots, limit) in [(0, 1), (55, 1), (1, 100), (1, 0)] {
            assert!(ItemStore::new(slots, limit).is_none());
        }
        let mut entity = super::super::BlockEntity::new(0);
        entity.items = ItemStore::new(54, 99).unwrap().sides(&[]);
        let block = BlockKey::parse("a:c").unwrap();
        assert_eq!(
            initialize("a", || {
                register(block, Block::new().block_entity(entity)).unwrap();
                0
            }),
            0
        );
        let mut bytes = [0; 32];
        let n = take(&mut bytes);
        assert_eq!(
            &bytes[..n as usize],
            b"RFB1\0\x03a:c\x20\x20\0\0\0\0\0\x36\x63\0"
        );
    }

    #[test]
    fn resource_descriptors_protect_ownership_and_escape_light_bits() {
        use super::super::resource::{ResourceKey, ResourceTank};
        let block = BlockKey::parse("a:c").unwrap();
        let build = |id| {
            let mut entity = super::super::BlockEntity::new(-1);
            entity.resource = ResourceTank::new(ResourceKey::parse(id).unwrap(), 40);
            Block::new().light(15).block_entity(entity)
        };
        assert_eq!(
            initialize("a", || {
                assert_eq!(
                    register(block, build("other:charge")),
                    Err(RegistrationError::ForeignNamespace)
                );
                register(block, build("a:charge")).unwrap();
                0
            }),
            0
        );
        let mut bytes = [0; 64];
        let n = take(&mut bytes);
        assert_eq!(
            &bytes[..n as usize],
            b"RFB1\0\x03a:c\x20\x1f\0\xff\xff\xff\xff\0\x08a:charge\0\0\0\0\0\0\0\x28\x3f"
        );
    }

    #[test]
    fn block_items_share_item_ordering_and_cannot_shadow_use() {
        let key = BlockKey::parse("a:b").unwrap();
        assert_eq!(
            initialize("a", || phase::initialize("a", || {
                register(
                    key,
                    Block::new()
                        .sound(BlockSound::Glass)
                        .light(15)
                        .strength(-1., 0.)
                        .no_collision()
                        .requires_correct_tool(),
                )
                .unwrap();
                assert_eq!(
                    register_item(key, || Item::new().on_use(|_, _, _| unreachable!())),
                    Err(RegistrationError::IncompatibleBlockItem)
                );
                let item = register_item(key, || {
                    register(BlockKey::parse("a:c").unwrap(), Block::new().no_occlusion()).unwrap();
                    Item::new().creative_tab(CreativeTab::BUILDING_BLOCKS)
                })
                .unwrap();
                assert_eq!(item.as_str(), key.as_str());
                assert_eq!(
                    phase::register(item, || unreachable!()),
                    Err(RegistrationError::Duplicate)
                );
                0
            })),
            0
        );
        let mut out = [0; 64];
        assert_eq!(take(&mut out[..27]), -1);
        assert_eq!(take(&mut out), 28);
        assert_eq!(&out[..12], b"RFB1\0\x03a:b\x07\x0f\x06");
        assert_eq!(&out[20..28], b"\0\x03a:c\x08\0\0");
        assert_eq!(take(&mut out), -1);
        let tab = b"minecraft:building_blocks";
        let length = phase::take(&mut out);
        assert_eq!(&out[..15], b"RFI1\0\x03a:b\0\0\0\0\0\xa0");
        assert_eq!(&out[17..length as usize], tab);
    }

    #[test]
    fn active_slots_preserve_registration_order_across_plain_blocks() {
        fn first(
            _: &Player<'_, '_>,
            _: &Level<'_, '_>,
            _: &BlockPos<'_, '_>,
        ) -> crate::Result<InteractionResult> {
            Ok(InteractionResult::SuccessServer)
        }
        fn second(
            _: &Player<'_, '_>,
            _: &Level<'_, '_>,
            _: &BlockPos<'_, '_>,
        ) -> crate::Result<InteractionResult> {
            Ok(InteractionResult::Fail)
        }
        assert_eq!(
            initialize("a", || {
                register(BlockKey::parse("a:b").unwrap(), Block::new().on_use(first)).unwrap();
                register(BlockKey::parse("a:c").unwrap(), Block::new()).unwrap();
                register(BlockKey::parse("a:d").unwrap(), Block::new().on_use(second)).unwrap();
                0
            }),
            0
        );
        let mut payload = [0; 28];
        assert_eq!(take(&mut payload[..27]), -1);
        assert_eq!(take(&mut payload), 28);
        assert_eq!([payload[9], payload[17], payload[25]], [16, 0, 16]);
        let callbacks = &HANDLERS.get().unwrap().uses;
        assert_eq!(callbacks.len(), 2);
        assert!(std::ptr::fn_addr_eq(callbacks[0], first as BlockUse));
        assert!(std::ptr::fn_addr_eq(callbacks[1], second as BlockUse));
    }

    #[test]
    fn entity_data_and_ticker_slots_are_independent_of_use_handlers() {
        use crate::content::BlockEntity;
        assert_eq!(
            initialize("a", || {
                register(
                    BlockKey::parse("a:b").unwrap(),
                    Block::new().block_entity(BlockEntity::new(i32::MIN)),
                )
                .unwrap();
                register(
                    BlockKey::parse("a:c").unwrap(),
                    Block::new().block_entity(
                        BlockEntity::new(-1)
                            .publish_render_data()
                            .server_tick(|t| t.data.wrapping_add(1)),
                    ),
                )
                .unwrap();
                PHASE.with_borrow(|phase| {
                    let Phase::Registering(batch) = phase else {
                        unreachable!()
                    };
                    assert_eq!(batch.bytes.len(), 28);
                    assert_eq!(batch.bytes[9], 32);
                    assert_eq!(&batch.bytes[12..16], &i32::MIN.to_be_bytes());
                    assert_eq!(batch.bytes[21], 96);
                    assert_eq!(batch.bytes[11], 0);
                    assert_eq!(batch.bytes[23], 64);
                    assert_eq!(&batch.bytes[24..28], &(-1i32).to_be_bytes());
                    assert_eq!(batch.handlers.ticks.len(), 1);
                    assert!(batch.handlers.uses.is_empty());
                });
                -2
            }),
            -2
        );
        assert_eq!(take(&mut [0; 28]), -1);
    }

    #[test]
    fn fire_has_a_single_block_factory_and_preserves_sound() {
        let flame = Block::new().sound(BlockSound::Wood).light(8).fire();
        for conflict in [
            flame.switchable(|_| None),
            flame.block_entity(super::super::BlockEntity::new(3)),
            flame.on_use(|_, _, _| Ok(InteractionResult::Pass)),
            flame.weathering(super::super::tables::CopperAge::Weathered),
        ] {
            assert_eq!(
                conflict.validate(),
                Err(RegistrationError::IncompatibleFireBlock)
            );
        }
        let key = BlockKey::parse("rf:a").unwrap();
        assert_eq!(
            initialize("rf", || {
                register(key, flame).unwrap();
                0
            }),
            0
        );
        let mut bytes = [0; 13];
        assert_eq!(take(&mut bytes), 13);
        assert_eq!(&bytes, b"RFB1\0\x04rf:a\0\x08\x82");
    }

    #[test]
    fn weathering_has_a_single_block_factory() {
        let aged = Block::new().weathering(super::super::tables::CopperAge::Exposed);
        for conflict in [
            aged.switchable(|_| None),
            aged.block_entity(super::super::BlockEntity::new(3)),
            aged.on_use(|_, _, _| Ok(InteractionResult::Pass)),
        ] {
            assert_eq!(
                conflict.validate(),
                Err(RegistrationError::IncompatibleWeathering)
            );
        }
        assert!(aged.validate().is_ok());
    }

    #[test]
    fn switch_conflicts_fail_before_reserving_the_block_or_callback() {
        assert_eq!(
            initialize("a", || {
                let key = BlockKey::parse("a:b").unwrap();
                let switch = Block::new().light(13).switchable(|s| Some(!s.lit));
                for conflict in [
                    switch.on_use(|_, _, _| Ok(InteractionResult::Pass)),
                    switch.block_entity(super::super::BlockEntity::new(0)),
                ] {
                    assert_eq!(
                        register(key, conflict),
                        Err(RegistrationError::IncompatibleSwitch)
                    );
                }
                register(key, switch).unwrap();
                PHASE.with_borrow(|phase| {
                    let Phase::Registering(batch) = phase else {
                        unreachable!()
                    };
                    assert_eq!(batch.bytes, b"RFB1\0\x03a:b\0\x4d\0");
                    assert_eq!(batch.handlers.switches.len(), 1);
                    assert!(batch.handlers.ticks.is_empty() && batch.handlers.uses.is_empty());
                });
                -2
            }),
            -2
        );
    }

    #[test]
    fn maximum_definition_fits_without_wrapping_the_key_length() {
        let name = format!("a:{}", "z".repeat(65525));
        let mut out = vec![0; 65536];
        assert_eq!(
            initialize("a", || {
                register(BlockKey::parse(&name).unwrap(), Block::new()).unwrap();
                assert_eq!(
                    register(BlockKey::parse("a:z").unwrap(), Block::new()),
                    Err(RegistrationError::DescriptorFull)
                );
                0
            }),
            0
        );
        assert_eq!(take(&mut out), 65536);
        assert_eq!(&out[4..6], &65527_u16.to_be_bytes());
    }
}
