//! Register custom pathfinding mobs during common initialization.
//!
//! ```no_run
//! use fabric::content::{Item, ItemKey, mob::*};
//!
//! fn glider(spawn: MobSpawn) -> MobData {
//!     MobData::new(spawn.entity_id())
//! }
//!
//! fn register() {
//!     let mob = MobKey::parse("amber:glider").unwrap();
//!     mob.register(MobType::new(MobCategory::Creature, glider)
//!         .dimensions(0.6, 1.1).tracking(8, 3).persistent()).unwrap();
//!     ItemKey::parse("amber:glider_spawn_egg").unwrap()
//!         .register(|| Item::new().spawn_egg(mob)).unwrap();
//! }
//! ```
//!
//! The factory runs on server creation, including reload, with no live Java
//! references. Saved data supersedes the defaults. Clients receive the
//! authoritative state from Minecraft instead of running a second factory.
//! Entity rendering and biome spawn rules are separate from registration.

use std::{cell::RefCell, collections::BTreeSet, fmt, sync::OnceLock};

mod attributes;
mod goals;
pub use attributes::{Attribute, AttributeTarget, Modifier, Operation};
#[doc(hidden)]
pub use goals::dispatch;
pub use goals::{Controls, Goal, GoalAction, GoalCheck, GoalContext, GoalEvent};
mod render;
mod spawn;
pub use render::{Cuboid, ModelLayer, Renderer};
#[doc(hidden)]
pub use spawn::check as check_spawn;
pub use spawn::{Biomes, GroundSpawn, SpawnSite, Surface};

#[cfg(test)]
mod tests;

/// An entity type key, distinct from an item ID even for matching names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MobKey<'a>(&'a str);

impl<'a> MobKey<'a> {
    pub fn parse(name: &'a str) -> Result<Self, RegistrationError> {
        super::ItemKey::parse(name)
            .map(|key| Self(key.as_str()))
            .map_err(|_| RegistrationError::InvalidKey)
    }

    pub const fn as_str(self) -> &'a str {
        self.0
    }

    /// Queue this mob in the current mod's namespace. Call before declaring
    /// its spawn egg. The entire batch is discarded if initialization fails.
    pub fn register(self, mob: MobType) -> Result<Self, RegistrationError> {
        if !fabric_bindings::CONTENT_MOBS {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.mobs]__");
            let _ = std::hint::black_box(mob);
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
        register(self, mob)?;
        Ok(self)
    }
}

/// The category Minecraft uses for mob caps and targeting rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum MobCategory {
    Monster = 0,
    Creature = 1,
    Ambient = 2,
    Axolotls = 3,
    UndergroundWaterCreature = 4,
    WaterCreature = 5,
    WaterAmbient = 6,
    Misc = 7,
}

/// Server-local inputs available before adding the mob to the level.
#[derive(Clone, Copy, Debug)]
pub struct MobSpawn {
    id: i32,
}

impl MobSpawn {
    /// Runtime entity ID. This is not a stable identifier across loads.
    pub const fn entity_id(self) -> i32 {
        self.id
    }
}

/// One signed integer of custom state per instance, synchronized by Minecraft
/// and stored in the mob's save data under `RustFabricData`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MobData(i32);

impl MobData {
    pub const fn new(value: i32) -> Self {
        Self(value)
    }

    pub const fn value(self) -> i32 {
        self.0
    }
}

type Factory = fn(MobSpawn) -> MobData;

/// Settings for a new mob, including a Rust factory called on each creation.
#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct MobType {
    category: MobCategory,
    factory: Factory,
    width: f32,
    height: f32,
    range: i32,
    interval: i32,
    persistent: bool,
    spawn: Option<GroundSpawn>,
    renderer: Option<Renderer>,
    attributes: &'static [Attribute],
    goals: &'static [Goal],
}

impl MobType {
    pub const fn new(category: MobCategory, factory: Factory) -> Self {
        Self {
            category,
            factory,
            width: 0.6,
            height: 1.8,
            range: 5,
            interval: 3,
            persistent: false,
            spawn: None,
            renderer: None,
            attributes: &[],
            goals: &[],
        }
    }

    /// Width and height in blocks, finite and strictly positive.
    pub const fn dimensions(mut self, width: f32, height: f32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// Client range in chunks and update interval in ticks.
    pub const fn tracking(mut self, chunks: i32, ticks: i32) -> Self {
        self.range = chunks;
        self.interval = ticks;
        self
    }

    /// New instances require persistence instead of normal distance despawn.
    /// Both normal and persistent mobs support Minecraft saving and loading.
    pub const fn persistent(mut self) -> Self {
        self.persistent = true;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegistrationError {
    InvalidKey,
    OutsideInitializer,
    ForeignNamespace,
    Duplicate,
    InvalidDimensions,
    InvalidTracking,
    InvalidGroundSpawn,
    InvalidRenderer,
    InvalidAttribute,
    DescriptorFull,
}

impl fmt::Display for RegistrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidKey => "expected a lowercase namespaced mob identifier",
            Self::OutsideInitializer => "register mobs on the common initializer thread",
            Self::ForeignNamespace => "mob namespace must match the mod ID",
            Self::Duplicate => "duplicate mob registration",
            Self::InvalidDimensions => "mob dimensions must be finite and positive",
            Self::InvalidGroundSpawn => "expected positive ground spawn weights and groups, ordered height and light bounds (0..=15 light) for a monster or creature",
            Self::InvalidAttribute => "expected distinct, finite attributes and owned modifier IDs with ordered bounds",
            Self::InvalidRenderer => "expected a finite shadow, valid texture and 1 to 255 cuboids inside the texture",
            Self::InvalidTracking => "mob tracking requires a positive range in representable blocks and a positive interval",
            Self::DescriptorFull => "mob definitions exceed the 64 KiB registration limit",
        })
    }
}

impl std::error::Error for RegistrationError {}

// Keep the bootstrap data on the single initializer thread. Only the immutable
// dispatch table outlives installation. No per-entity native handles or locks.
struct Handlers {
    predicate: Option<fn(SpawnSite) -> bool>,
    create: Factory,
    goals: &'static [Goal],
}

struct Batch {
    owner: &'static str,
    names: BTreeSet<Box<str>>,
    factories: Vec<Handlers>,
    bytes: Vec<u8>,
}

enum Phase {
    Closed,
    Registering(Batch),
    Ready(Batch),
}

thread_local! {
    static PHASE: RefCell<Phase> = const { RefCell::new(Phase::Closed) };
}

static FACTORIES: OnceLock<Vec<Handlers>> = OnceLock::new();

pub(super) fn initialize(owner: &'static str, run: impl FnOnce() -> i32) -> i32 {
    if !PHASE.with_borrow(|phase| matches!(phase, Phase::Closed)) {
        return -2;
    }
    PHASE.set(Phase::Registering(Batch {
        owner,
        names: BTreeSet::new(),
        factories: Vec::new(),
        bytes: b"RFM1".to_vec(),
    }));
    // The runtime contains panics and reports initialization failure by status.
    let status = run();
    let Phase::Registering(batch) = PHASE.replace(Phase::Closed) else {
        return -2;
    };
    if status >= 0 {
        PHASE.set(Phase::Ready(batch));
    }
    status
}

pub(super) fn declared(key: MobKey<'_>) -> bool {
    PHASE.with_borrow(
        |phase| matches!(phase,Phase::Registering(batch) if batch.names.contains(key.0)),
    )
}

fn write_key(name: &str, out: &mut Vec<u8>) -> Result<(), RegistrationError> {
    let len = u16::try_from(name.len()).map_err(|_| RegistrationError::DescriptorFull)?;
    super::ItemKey::parse(name).map_err(|_| RegistrationError::InvalidKey)?;
    out.extend(len.to_be_bytes());
    out.extend_from_slice(name.as_bytes());
    Ok(())
}

fn register(key: MobKey<'_>, mob: MobType) -> Result<(), RegistrationError> {
    PHASE.with_borrow_mut(|phase| {
        let Phase::Registering(batch) = phase else {
            return Err(RegistrationError::OutsideInitializer);
        };
        if !key
            .0
            .strip_prefix(batch.owner)
            .is_some_and(|s| s.starts_with(':'))
        {
            return Err(RegistrationError::ForeignNamespace);
        }
        if !mob.width.is_finite()
            || !mob.height.is_finite()
            || mob.width <= 0.0
            || mob.height <= 0.0
        {
            return Err(RegistrationError::InvalidDimensions);
        }
        if !(1..=i32::MAX / 16).contains(&mob.range) || mob.interval <= 0 {
            return Err(RegistrationError::InvalidTracking);
        }
        let mut extra = Vec::new();
        if let Some(rule) = mob.spawn {
            rule.encode(mob.category, &mut extra)?;
        }
        if let Some(renderer) = mob.renderer {
            renderer.encode(&mut extra)?;
        }
        if !mob.attributes.is_empty() {
            attributes::encode(batch.owner, mob.attributes, &mut extra)?;
        }
        if !mob.goals.is_empty() {
            goals::encode(mob.goals, &mut extra)?;
        }
        // 2 bytes key length + 2 flag bytes + 4 big-endian words.
        if key.0.len() + extra.len() > (1_usize << 16).saturating_sub(batch.bytes.len() + 20) {
            return Err(RegistrationError::DescriptorFull);
        }
        if !batch.names.insert(key.0.into()) {
            return Err(RegistrationError::Duplicate);
        }
        batch
            .bytes
            .extend_from_slice(&(key.0.len() as u16).to_be_bytes());
        batch.bytes.extend_from_slice(key.0.as_bytes());
        let flags = u8::from(mob.persistent)
            | (u8::from(!mob.attributes.is_empty()) << 1)
            | (u8::from(!mob.goals.is_empty()) << 2)
            | (u8::from(mob.spawn.is_some()) << 5)
            | (u8::from(mob.renderer.is_some()) << 6);
        batch.bytes.extend([mob.category as u8, flags]);
        batch.bytes.extend(mob.width.to_be_bytes());
        batch.bytes.extend(mob.height.to_be_bytes());
        batch.bytes.extend(mob.range.to_be_bytes());
        batch.bytes.extend(mob.interval.to_be_bytes());
        batch.bytes.extend(extra);
        batch.factories.push(Handlers {
            predicate: mob.spawn.and_then(|rule| rule.predicate),
            create: mob.factory,
            goals: mob.goals,
        });
        Ok(())
    })
}

#[doc(hidden)]
pub fn definitions(out: &mut [u8]) -> i32 {
    PHASE.with_borrow_mut(|phase| {
        let Phase::Ready(batch) = phase else {
            return -1;
        };
        let len = batch.bytes.len();
        let Some(target) = out.get_mut(..len) else {
            return -1;
        };
        if !batch.factories.is_empty()
            && FACTORIES.set(std::mem::take(&mut batch.factories)).is_err()
        {
            *phase = Phase::Closed;
            return -1;
        }
        target.copy_from_slice(&batch.bytes);
        *phase = Phase::Closed;
        len as i32
    })
}

#[doc(hidden)]
pub fn create(slot: i32, id: i32) -> i64 {
    let Some(factory) = FACTORIES.get().and_then(|table| table.get(slot as usize)) else {
        return 0;
    };
    // Reserve zero for a missing slot and allow every possible i32 result.
    (1_i64 << 32) | i64::from((factory.create)(MobSpawn { id }).value() as u32)
}
