//! Fabric API lookups with an Integer result and a nullable Direction context.
//! Register direct providers for your own types and fallback providers for
//! named types from any mod, including optional dependencies. Consumers can
//! query compatible providers from other mods using their public identifiers.
//! There is no result cache. A lookup resolves the current object on the owner
//! thread and never implicitly loads an absent chunk.
//!
//! ```no_run
//! use fabric::{content::{BlockKey, RegistrationError, lookup::BlockLookup}, minecraft::Direction};
//!
//! fn register(brick: BlockKey<'_>) -> Result<(), RegistrationError> {
//!     let power = BlockLookup::parse("amber:power")?;
//!     power.register_for(brick, |query| (query.side != Some(Direction::Down)).then_some(12))
//! }
//! ```

use super::{AttachmentTarget, BlockKey, ItemKey, RegistrationError, mob::MobKey};
use crate::{
    java::{JObject, Java},
    minecraft::{Direction, Level, ServerLevel},
    server::blocks::BlockPos,
};
use jni::{JValue, errors::Error, jni_sig, jni_str, objects::Auto};
use std::{cell::RefCell, collections::BTreeSet, sync::OnceLock};

/// No side means unrestricted access, distinct from any of the six faces.
#[derive(Clone, Copy, Debug)]
pub struct BlockQuery {
    pub position: BlockPos,
    pub side: Option<Direction>,
}

/// The numeric entity ID is local to this level and session, never a persistent key.
#[derive(Clone, Copy, Debug)]
pub struct EntityQuery {
    pub id: i32,
    pub position: BlockPos,
    pub side: Option<Direction>,
}

mod sealed {
    use super::*;
    pub trait LevelView {
        fn access_level<R>(
            &self,
            run: impl for<'a> FnOnce(&mut Java<'_, 'a>, &JObject<'a>) -> crate::Result<R>,
        ) -> crate::Result<R>;
    }
}

/// A live world. The bridge rejects client, off-owner and parallel access.
pub trait LookupLevel: sealed::LevelView {}
macro_rules! level {
    ($name:ident) => {
        impl LookupLevel for $name<'_, '_> {}
        impl sealed::LevelView for $name<'_, '_> {
            fn access_level<R>(
                &self,
                run: impl for<'a> FnOnce(&mut Java<'_, 'a>, &JObject<'a>) -> crate::Result<R>,
            ) -> crate::Result<R> {
                self.with_java(|java, level| run(java, level.as_ref()))
            }
        }
    };
}
level!(Level);
level!(ServerLevel);

pub(super) fn side_index(side: Option<Direction>) -> crate::Result<i32> {
    match side {
        None => Ok(-1),
        Some(Direction::Unknown(_)) => Err(Error::WrongObjectType),
        Some(side) => Ok(side.ordinal()),
    }
}

fn unpack(value: i64) -> crate::Result<Option<i32>> {
    match value >> 32 {
        0 if value == 0 => Ok(None),
        1 => Ok(Some(value as i32)),
        _ => Err(Error::WrongObjectType),
    }
}

/// Return immutable, integer-valued Fabric render data from a loaded server
/// position. Absent data and providers of other types both yield None.
/// This does not load chunks or retain the live block entity.
pub fn render_data(level: &impl LookupLevel, position: BlockPos) -> crate::Result<Option<i32>> {
    if !fabric_bindings::CONTENT_RENDER_READ {
        return fabric_bindings::omitted("__rustfabric_use_v2[content.render_read]__");
    }
    level.access_level(|java, world| {
        unpack(
            java.env
                .call_static_method(
                    java.bridge,
                    jni_str!("blockRenderData"),
                    jni_sig!("(Ljava/lang/Object;III)J"),
                    &[
                        JValue::Object(world),
                        JValue::Int(position.x),
                        JValue::Int(position.y),
                        JValue::Int(position.z),
                    ],
                )?
                .j()?,
        )
    })
}

/// Read the live biome key as an owned namespaced name. Returns None when
/// the server position is unloaded or out of bounds, the view does not
/// expose biomes, or the biome has no registry key.
pub fn biome_id(level: &impl LookupLevel, position: BlockPos) -> crate::Result<Option<String>> {
    if !fabric_bindings::CONTENT_BIOME_READ {
        return fabric_bindings::omitted("__rustfabric_use_v2[content.biome_read]__");
    }
    level.access_level(|java, world| {
        let value = java
            .env
            .call_static_method(
                java.bridge,
                jni_str!("biomeId"),
                jni_sig!("(Ljava/lang/Object;III)Ljava/lang/String;"),
                &[
                    JValue::Object(world),
                    JValue::Int(position.x),
                    JValue::Int(position.y),
                    JValue::Int(position.z),
                ],
            )?
            .l()?;
        if value.is_null() {
            return Ok(None);
        }
        let name = Auto::new(java.env.cast_local::<jni::objects::JString>(value)?);
        name.try_to_string(java.env).map(Some)
    })
}

/// A block lookup identified by its namespaced Fabric API key.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct BlockLookup<'a>(ItemKey<'a>);

impl<'a> BlockLookup<'a> {
    pub fn parse(key: &'a str) -> Result<Self, RegistrationError> {
        ItemKey::parse(key).map(Self)
    }

    /// Run on every matching query. Return None to allow Fabric fallbacks.
    pub fn register_for(
        self,
        block: BlockKey<'_>,
        provider: fn(BlockQuery) -> Option<i32>,
    ) -> Result<(), RegistrationError> {
        if !fabric_bindings::CONTENT_BLOCK_PROVIDER {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.block_provider]__");
            std::hint::black_box(provider);
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
        super::block::require_declared(block)?;
        register(self.0, block.as_str(), Provider::Block(provider))
    }

    /// Provide this mod's lookup on a named block type, including types
    /// registered later by another mod. A direct provider gets first refusal.
    /// Returning `None` continues Fabric's fallback chain. No result is cached.
    pub fn register_fallback_for(
        self,
        target: BlockKey<'_>,
        provider: fn(BlockQuery) -> Option<i32>,
    ) -> Result<(), RegistrationError> {
        if !fabric_bindings::CONTENT_BLOCK_FALLBACK {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.block_fallback]__");
            std::hint::black_box(provider);
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
        register(self.0, target.as_str(), Provider::BlockFallback(provider))
    }

    /// Return None for an unloaded position, absent provider or declined request.
    pub fn find(
        self,
        level: &impl LookupLevel,
        position: BlockPos,
        side: Option<Direction>,
    ) -> crate::Result<Option<i32>> {
        if !fabric_bindings::CONTENT_BLOCK_LOOKUP {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.block_lookup]__");
        }
        let face = side_index(side)?;
        level.access_level(|java, world| {
            let key = Auto::new(java.env.new_string(self.0.as_str())?);
            unpack(
                java.env
                    .call_static_method(
                        java.bridge,
                        jni_str!("blockLookup"),
                        jni_sig!("(Ljava/lang/Object;Ljava/lang/String;IIII)J"),
                        &[
                            JValue::Object(world),
                            JValue::Object(&key),
                            JValue::Int(position.x),
                            JValue::Int(position.y),
                            JValue::Int(position.z),
                            JValue::Int(face),
                        ],
                    )?
                    .j()?,
            )
        })
    }
}

/// A separate entity lookup. A block lookup can have the same name.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct EntityLookup<'a>(ItemKey<'a>);

impl<'a> EntityLookup<'a> {
    pub fn parse(key: &'a str) -> Result<Self, RegistrationError> {
        ItemKey::parse(key).map(Self)
    }

    /// Register a provider for a mob declared by this common initializer.
    pub fn register_for(
        self,
        mob: MobKey<'_>,
        provider: fn(EntityQuery) -> Option<i32>,
    ) -> Result<(), RegistrationError> {
        if !fabric_bindings::CONTENT_ENTITY_PROVIDER {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.entity_provider]__");
            std::hint::black_box(provider);
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
        if !super::mob::declared(mob) {
            return Err(RegistrationError::UnregisteredMob);
        }
        register(self.0, mob.as_str(), Provider::Entity(provider))
    }

    /// Provide this mod's lookup on a named entity type, including types
    /// registered later by another mod. A direct provider gets first refusal.
    /// Returning `None` continues Fabric's fallback chain. No result is cached.
    pub fn register_fallback_for(
        self,
        target: MobKey<'_>,
        provider: fn(EntityQuery) -> Option<i32>,
    ) -> Result<(), RegistrationError> {
        if !fabric_bindings::CONTENT_ENTITY_FALLBACK {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.entity_fallback]__");
            std::hint::black_box(provider);
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
        register(self.0, target.as_str(), Provider::EntityFallback(provider))
    }

    /// Query the current entity without retaining it. Removed entities return None.
    pub fn find(
        self,
        entity: &impl AttachmentTarget,
        side: Option<Direction>,
    ) -> crate::Result<Option<i32>> {
        if !fabric_bindings::CONTENT_ENTITY_LOOKUP {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.entity_lookup]__");
        }
        let face = side_index(side)?;
        entity.access(|java, target| {
            let key = Auto::new(java.env.new_string(self.0.as_str())?);
            unpack(
                java.env
                    .call_static_method(
                        java.bridge,
                        jni_str!("entityLookup"),
                        jni_sig!("(Ljava/lang/Object;Ljava/lang/String;I)J"),
                        &[
                            JValue::Object(target),
                            JValue::Object(&key),
                            JValue::Int(face),
                        ],
                    )?
                    .j()?,
            )
        })
    }
}

enum Provider {
    Block(fn(BlockQuery) -> Option<i32>),
    BlockFallback(fn(BlockQuery) -> Option<i32>),
    Entity(fn(EntityQuery) -> Option<i32>),
    EntityFallback(fn(EntityQuery) -> Option<i32>),
}

impl Provider {
    fn call(&self, id: i32, position: BlockPos, face: i32) -> i64 {
        let side = match face {
            -1 => None,
            0..=5 => Some(Direction::from_ordinal(face)),
            _ => return -1,
        };
        let value = match self {
            Self::Block(provider) | Self::BlockFallback(provider) => {
                provider(BlockQuery { position, side })
            }
            Self::Entity(provider) | Self::EntityFallback(provider) => {
                provider(EntityQuery { id, position, side })
            }
        };
        value.map_or(0, |v| (1_i64 << 32) | i64::from(v as u32))
    }
}

struct Definitions {
    owner: &'static str,
    seen: BTreeSet<(u8, Box<str>, Box<str>)>,
    handlers: Vec<Provider>,
    bytes: Vec<u8>,
}

enum Phase {
    Closed,
    Open(Definitions),
    Ready(Definitions),
}

thread_local! {
    static PHASE:RefCell<Phase>=const{RefCell::new(Phase::Closed)};
}
static HANDLERS: OnceLock<Vec<Provider>> = OnceLock::new();

pub(super) fn initialize(owner: &'static str, run: impl FnOnce() -> i32) -> i32 {
    if !PHASE.with_borrow(|phase| matches!(phase, Phase::Closed)) {
        return -2;
    }
    PHASE.set(Phase::Open(Definitions {
        owner,
        seen: BTreeSet::new(),
        handlers: vec![],
        bytes: b"RFL2".to_vec(),
    }));
    let status = run();
    let Phase::Open(definitions) = PHASE.replace(Phase::Closed) else {
        return -2;
    };
    if status >= 0 {
        PHASE.set(Phase::Ready(definitions))
    }
    status
}

fn register(key: ItemKey<'_>, target: &str, provider: Provider) -> Result<(), RegistrationError> {
    PHASE.with_borrow_mut(|phase| {
        let Phase::Open(batch) = phase else {
            return Err(RegistrationError::OutsideInitializer);
        };
        let name = key.as_str();
        if !name
            .strip_prefix(batch.owner)
            .is_some_and(|rest| rest.starts_with(':'))
        {
            return Err(RegistrationError::ForeignNamespace);
        }
        let kind = match provider {
            Provider::Block(_) => 0,
            Provider::Entity(_) => 1,
            Provider::BlockFallback(_) => 2,
            Provider::EntityFallback(_) => 3,
        };
        if batch.bytes.len() + 5 + name.len() + target.len() > 65536 {
            return Err(RegistrationError::DescriptorFull);
        }
        if !batch.seen.insert((kind, name.into(), target.into())) {
            return Err(RegistrationError::Duplicate);
        }
        batch.bytes.push(kind);
        for text in [name, target] {
            batch.bytes.extend((text.len() as u16).to_be_bytes());
            batch.bytes.extend_from_slice(text.as_bytes());
        }
        batch.handlers.push(provider);
        Ok(())
    })
}

#[doc(hidden)]
pub fn take(out: &mut [u8]) -> i32 {
    PHASE.with_borrow_mut(|phase| {
        let Phase::Ready(batch) = phase else {
            return -1;
        };
        let n = batch.bytes.len();
        let Some(buffer) = out.get_mut(..n) else {
            return -1;
        };
        if HANDLERS.set(std::mem::take(&mut batch.handlers)).is_err() {
            return -1;
        }
        buffer.copy_from_slice(&batch.bytes);
        *phase = Phase::Closed;
        n as i32
    })
}

/// Pure callbacks. Do not capture Java references or acquire registry locks.
#[doc(hidden)]
pub fn invoke(slot: i32, id: i32, x: i32, y: i32, z: i32, face: i32) -> i64 {
    let Some(provider) = HANDLERS
        .get()
        .and_then(|handlers| handlers.get(slot as usize))
    else {
        return -1;
    };
    provider.call(id, BlockPos::new(x, y, z), face)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn side_and_absence_preserve_every_valid_payload() {
        let block = Provider::Block(|q| q.side.map(|_| q.position.x));
        let entity = Provider::Entity(|q| Some(q.id));
        for n in [i32::MIN, -1, 0, 1, i32::MAX] {
            let pos = BlockPos::new(n, 12, 33);
            assert_eq!(unpack(block.call(n, pos, -1)).unwrap(), None);
            for i in 0..6 {
                let side = Direction::from_ordinal(i);
                assert_eq!(side_index(Some(side)).unwrap(), i);
                assert_eq!(unpack(block.call(0, pos, i)).unwrap(), Some(n));
                assert_eq!(unpack(entity.call(n, pos, i)).unwrap(), Some(n));
            }
            assert!(unpack(block.call(0, pos, 6)).is_err());
        }
        assert!(side_index(Some(Direction::Unknown(1))).is_err());
        assert!(unpack(1).is_err());
    }

    #[test]
    fn fallback_identity_is_separate_and_only_the_api_must_be_local() {
        let key = ItemKey::parse("a:power").unwrap();
        let foreign = "other:optional";
        let block = || Provider::BlockFallback(|q| q.side.map(|_| q.position.y));
        assert_eq!(
            initialize("a", || {
                register(key, foreign, block()).unwrap();
                assert_eq!(
                    register(key, foreign, block()),
                    Err(RegistrationError::Duplicate)
                );
                assert_eq!(
                    register(ItemKey::parse("other:power").unwrap(), foreign, block()),
                    Err(RegistrationError::ForeignNamespace)
                );
                register(key, foreign, Provider::EntityFallback(|q| Some(q.id))).unwrap();
                register(key, "a:local", Provider::Block(|_| None)).unwrap();
                register(key, "a:local", block()).unwrap();
                PHASE.with_borrow(|phase| {
                    let Phase::Open(batch) = phase else {
                        panic!("lookup registration ended early")
                    };
                    assert_eq!(batch.handlers.len(), 4);
                    let first = b"RFL2\x02\x00\x07a:power\x00\x0eother:optional";
                    assert!(batch.bytes.starts_with(first));
                    assert_eq!(batch.bytes[first.len()], 3);
                    let pos = BlockPos::new(0, -3, 0);
                    assert_eq!(unpack(batch.handlers[0].call(0, pos, 0)).unwrap(), Some(-3));
                    assert_eq!(unpack(batch.handlers[0].call(0, pos, -1)).unwrap(), None);
                    assert_eq!(
                        unpack(batch.handlers[1].call(i32::MIN, pos, -1)).unwrap(),
                        Some(i32::MIN)
                    );
                });
                -1
            }),
            -1
        );
        assert_eq!(
            register(key, foreign, block()),
            Err(RegistrationError::OutsideInitializer)
        );
    }

    #[test]
    fn registration_checks_target_pair_and_closes_after_failure() {
        let key = ItemKey::parse("a:key").unwrap();
        let block = || Provider::Block(|_| Some(1));
        assert_eq!(
            initialize("a", || {
                register(key, "a:brick", block()).unwrap();
                register(key, "a:brick", Provider::Entity(|_| None)).unwrap();
                register(key, "a:other", block()).unwrap();
                assert_eq!(
                    register(key, "a:brick", block()),
                    Err(RegistrationError::Duplicate)
                );
                assert_eq!(
                    register(ItemKey::parse("aa:key").unwrap(), "a:brick", block()),
                    Err(RegistrationError::ForeignNamespace)
                );
                -2
            }),
            -2
        );
        assert_eq!(
            register(key, "a:brick", block()),
            Err(RegistrationError::OutsideInitializer)
        );
        assert_eq!(take(&mut [0; 64]), -1);
    }
}
