//! Server-owned entity attachments. Register each key once during common initialization
//! and capture its typed handle in a local callback. No entity references are retained.
//!
//! ```no_run
//! use fabric::content::{AttachmentOptions, EntityAttachment};
//! use fabric::event::ServerPlayerEvents;
//!
//! fn register() {
//!     let visits = EntityAttachment::<i32>::register(
//!         "amber:visits",
//!         AttachmentOptions::new().persistent().copy_on_death(),
//!     ).unwrap();
//!     ServerPlayerEvents::JOIN.register_local(move |player| {
//!         let next = visits.get(player)?.unwrap_or(0).saturating_add(1);
//!         visits.set(player, next)?;
//!         Ok(())
//!     });
//! }
//! ```
//!
//! Persistence saves the value with the entity. Copying on death controls transfer
//! to a replacement entity independently. Neither option synchronizes private data
//! with clients. Keep the same value type for a persistent key across releases.

mod observe;
pub use observe::{AttachmentChange, AttachmentObserver, changed};

use super::batch::Batch;
use super::{ItemKey, RegistrationError};
use crate::{
    Result,
    java::{JObject, Java},
    minecraft::{Entity, LivingEntity, Mob, Player, ServerPlayer},
};
use jni::{JValue, errors::Error, jni_sig, jni_str};
use std::marker::PhantomData;

/// By default values last only for the entity's lifetime.
#[derive(Clone, Copy, Debug, Default)]
#[must_use]
pub struct AttachmentOptions(u8);

impl AttachmentOptions {
    pub const fn new() -> Self {
        Self(0)
    }

    /// Store the value in the world using the corresponding Minecraft codec.
    pub const fn persistent(self) -> Self {
        Self(self.0 | 2)
    }

    /// Ask Fabric to transfer the value on death and mob conversion.
    pub const fn copy_on_death(self) -> Self {
        Self(self.0 | 4)
    }
}

mod sealed {
    use super::*;
    pub trait EntityView {
        fn access<R>(
            &self,
            run: impl for<'a> FnOnce(&mut Java<'_, 'a>, &JObject<'a>) -> Result<R>,
        ) -> Result<R>;
    }

    pub trait Codec: Copy {
        const KIND: u8;
        fn encode(self) -> i32;
        fn decode(value: i32) -> Result<Self>;
    }
}

/// A live server entity view. Local callbacks run on the owner thread.
/// Parallel and off-owner views reject access before entering Java.
pub trait AttachmentTarget: sealed::EntityView {}
macro_rules! target {
    ($($name:ident),+) => { $(
        impl AttachmentTarget for $name<'_, '_> {}
        impl sealed::EntityView for $name<'_, '_> {
            fn access<R>(&self, run: impl for<'a> FnOnce(&mut Java<'_, 'a>, &JObject<'a>) -> Result<R>) -> Result<R> {
                self.with_java(|java, object| run(java, object.as_ref()))
            }
        }
    )+ };
}
target!(Entity, LivingEntity, Mob, Player, ServerPlayer);

/// Immutable values supported by both the wire format and the game's codecs.
pub trait AttachmentValue: sealed::Codec {}
impl AttachmentValue for i32 {}
impl AttachmentValue for bool {}
impl sealed::Codec for i32 {
    const KIND: u8 = 0;
    fn encode(self) -> i32 {
        self
    }
    fn decode(value: i32) -> Result<Self> {
        Ok(value)
    }
}
impl sealed::Codec for bool {
    const KIND: u8 = 1;
    fn encode(self) -> i32 {
        self.into()
    }
    fn decode(value: i32) -> Result<Self> {
        match value {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Error::WrongObjectType),
        }
    }
}

// The presence bit leaves all 32 payload bits available, including zero.
const PRESENT: i64 = 1 << 32;
pub(super) fn encode<T: AttachmentValue>(value: Option<T>) -> i64 {
    value.map_or(0, |v| PRESENT | i64::from(v.encode() as u32))
}
pub(super) fn decode<T: AttachmentValue>(value: i64) -> Result<Option<T>> {
    match value >> 32 {
        0 if value == 0 => Ok(None),
        1 => T::decode(value as i32).map(Some),
        _ => Err(Error::WrongObjectType),
    }
}

/// A mod-local handle. Fabric identifies saved values by their namespaced key,
/// never by this handle's compact registration slot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EntityAttachment<T> {
    slot: i32,
    value: PhantomData<T>,
}

impl<T: AttachmentValue> EntityAttachment<T> {
    /// Claim a unique key in the initializing mod's namespace.
    pub fn register(
        name: &str,
        options: AttachmentOptions,
    ) -> std::result::Result<Self, RegistrationError> {
        if !fabric_bindings::CONTENT_ATTACHMENTS {
            let _: Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.attachments]__");
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
        register(ItemKey::parse(name)?, options)
    }

    /// Read one current value. None means no value is attached.
    pub fn get(self, target: &impl AttachmentTarget) -> Result<Option<T>> {
        if !fabric_bindings::CONTENT_ATTACHMENT_READ {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.attachment_read]__");
        }
        target.access(|java, object| {
            decode(
                java.env
                    .call_static_method(
                        java.bridge,
                        jni_str!("attachmentRead"),
                        jni_sig!("(Ljava/lang/Object;I)J"),
                        &[JValue::Object(object), JValue::Int(self.slot)],
                    )?
                    .j()?,
            )
        })
    }

    /// Replace a value and return its previous value, if present.
    pub fn set(self, target: &impl AttachmentTarget, value: T) -> Result<Option<T>> {
        self.replace(target, Some(value))
    }

    /// Remove a value and return its previous value, if present.
    pub fn remove(self, target: &impl AttachmentTarget) -> Result<Option<T>> {
        self.replace(target, None)
    }

    fn replace(self, target: &impl AttachmentTarget, value: Option<T>) -> Result<Option<T>> {
        if !fabric_bindings::CONTENT_ATTACHMENT_WRITE {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.attachments.set.v1]__");
        }
        target.access(|java, object| {
            decode(
                java.env
                    .call_static_method(
                        java.bridge,
                        jni_str!("attachmentWrite"),
                        jni_sig!("(Ljava/lang/Object;IJ)J"),
                        &[
                            JValue::Object(object),
                            JValue::Int(self.slot),
                            JValue::Long(encode(value)),
                        ],
                    )?
                    .j()?,
            )
        })
    }
}

thread_local! {
    static BATCH: Batch = const { Batch::new() };
}

pub(super) fn initialize(owner: &'static str, run: impl FnOnce() -> i32) -> i32 {
    Batch::initialize(&BATCH, owner, b"RFA1", || {
        if fabric_bindings::CONTENT_ATTACHMENT_OBSERVE {
            observe::begin();
        }
        run()
    })
}

pub(super) fn take(out: &mut [u8]) -> i32 {
    let size = BATCH.with(|batch| batch.take(out));
    if size >= 0 && fabric_bindings::CONTENT_ATTACHMENT_OBSERVE && !observe::publish() {
        return -1;
    }
    size
}

fn register<T: AttachmentValue>(
    key: ItemKey<'_>,
    options: AttachmentOptions,
) -> std::result::Result<EntityAttachment<T>, RegistrationError> {
    let slot = BATCH.with(|batch| batch.push(key.as_str(), None, T::KIND | options.0))?;
    Ok(EntityAttachment {
        slot,
        value: PhantomData,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absence_is_distinct_from_all_valid_payloads() {
        for v in [None, Some(i32::MIN), Some(-1), Some(0), Some(i32::MAX)] {
            assert_eq!(decode::<i32>(encode(v)).unwrap(), v);
        }
        for v in [None, Some(true), Some(false)] {
            assert_eq!(decode::<bool>(encode(v)).unwrap(), v);
        }
        for raw in [-1, 1, PRESENT | 2, PRESENT * 2] {
            assert!(decode::<bool>(raw).is_err());
        }
    }

    #[test]
    fn attachments_reserve_one_slot_per_unique_typed_key() {
        let key = ItemKey::parse("a:x").unwrap();
        let options = AttachmentOptions::new().persistent().copy_on_death();
        assert_eq!(
            register::<i32>(key, options),
            Err(RegistrationError::OutsideInitializer)
        );
        assert_eq!(
            initialize("a", || {
                register::<i32>(key, options).unwrap();
                -1
            }),
            -1
        );
        let mut out = [0; 64];
        assert_eq!(take(&mut out), -1);
        assert_eq!(
            initialize("a", || {
                assert_eq!(
                    register::<i32>(ItemKey::parse("ab:x").unwrap(), options),
                    Err(RegistrationError::ForeignNamespace)
                );
                assert_eq!(register::<i32>(key, options).unwrap().slot, 0);
                assert_eq!(
                    register::<bool>(key, options),
                    Err(RegistrationError::Duplicate)
                );
                assert_eq!(
                    register::<bool>(ItemKey::parse("a:y").unwrap(), AttachmentOptions::new())
                        .unwrap()
                        .slot,
                    1
                );
                assert_eq!(
                    std::thread::spawn(move || register::<i32>(key, options))
                        .join()
                        .unwrap(),
                    Err(RegistrationError::OutsideInitializer)
                );
                0
            }),
            0
        );
        assert_eq!(
            register::<i32>(key, options),
            Err(RegistrationError::OutsideInitializer)
        );
        assert_eq!(take(&mut []), -1);
        let size = take(&mut out);
        assert_eq!(&out[..size as usize], b"RFA1\0\x03a:x\x06\0\x03a:y\x01");
        assert_eq!(take(&mut out), -1);
    }
}
