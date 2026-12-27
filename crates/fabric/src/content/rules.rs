//! Register world-persistent game rules during common initialization.
//!
//! ```no_run
//! use fabric::content::{GameRule, RuleCategory, RuleUpdate};
//! use fabric::event::ServerLifecycleEvents;
//!
//! fn register() {
//!     let limit = GameRule::integer(8, 0, 64)
//!         .category(RuleCategory::Spawning)
//!         .on_change(|value| println!("New spawn budget: {value}"))
//!         .register("amber:spawn_budget")
//!         .expect("register spawn budget");
//!     ServerLifecycleEvents::SERVER_STARTED.register_local(move |server| {
//!         let value = limit.get(server)?;
//!         if value == 0 {
//!             assert_eq!(limit.set(server, 1)?, RuleUpdate::Applied);
//!         }
//!         Ok(())
//!     });
//! }
//! ```
//!
//! Values belong to the world's server and are shared by its dimensions.
//! Retain the handle across loads and read through the current server or level.
//! Keep the type and range compatible with existing world saves.

use super::{ItemKey, RegistrationError, batch::Batch};
use crate::{
    Result,
    java::{JObject, Java},
    minecraft::{MinecraftServer, ServerLevel},
};
use jni::{JValue, errors::Error, jni_sig, jni_str};
use std::{cell::RefCell, marker::PhantomData, sync::OnceLock};

/// Where Minecraft displays the rule in the world creation screen.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(u8)]
pub enum RuleCategory {
    #[default]
    Misc,
    Player,
    Mobs,
    Spawning,
    Drops,
    Updates,
    Chat,
}

/// Whether the requested value was accepted. An invalid value leaves the
/// current rule unchanged and does not trigger its update callback.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[must_use]
pub enum RuleUpdate {
    Applied,
    OutOfRange { value: i32, min: i32, max: i32 },
}

mod sealed {
    use super::*;
    pub trait Target {
        fn access<R>(
            &self,
            run: impl for<'a> FnOnce(&mut Java<'_, 'a>, &JObject<'a>) -> Result<R>,
        ) -> Result<R>;
    }
    pub trait Value: Copy {
        const KIND: u8;
        fn encode(self) -> i32;
        fn decode(raw: i32) -> Result<Self>;
    }
}

/// A live Minecraft server or server level in an owner-thread callback.
pub trait RuleTarget: sealed::Target {}
macro_rules! target {
    ($($name:ident),+) => { $(
        impl RuleTarget for $name<'_, '_> {}
        impl sealed::Target for $name<'_, '_> {
            fn access<R>(&self, run: impl for<'a> FnOnce(&mut Java<'_, 'a>, &JObject<'a>) -> Result<R>) -> Result<R> {
                self.with_java(|java, object| run(java, object.as_ref()))
            }
        }
    )+ };
}
target!(MinecraftServer, ServerLevel);

/// Game rule values supported by the typed registry.
pub trait RuleValue: sealed::Value {}
impl RuleValue for i32 {}
impl RuleValue for bool {}

impl sealed::Value for i32 {
    const KIND: u8 = 0;
    fn encode(self) -> i32 {
        self
    }
    fn decode(raw: i32) -> Result<Self> {
        Ok(raw)
    }
}

impl sealed::Value for bool {
    const KIND: u8 = 1;
    fn encode(self) -> i32 {
        self.into()
    }
    fn decode(raw: i32) -> Result<Self> {
        match raw {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Error::WrongObjectType),
        }
    }
}

/// A typed key local to this mod. Contains no world or Java references.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GameRule<T> {
    slot: i32,
    min: i32,
    max: i32,
    value: PhantomData<T>,
}

/// A declaration awaiting registration in the initializing mod's namespace.
#[must_use]
pub struct GameRuleBuilder<T> {
    default: T,
    min: i32,
    max: i32,
    category: RuleCategory,
    listener: Option<Listener>,
}

impl GameRule<bool> {
    pub const fn boolean(default: bool) -> GameRuleBuilder<bool> {
        GameRuleBuilder {
            default,
            min: 0,
            max: 1,
            category: RuleCategory::Misc,
            listener: None,
        }
    }
}

impl GameRule<i32> {
    /// Define an inclusive range. Registration checks the default and both endpoints.
    pub const fn integer(default: i32, min: i32, max: i32) -> GameRuleBuilder<i32> {
        GameRuleBuilder {
            default,
            min,
            max,
            category: RuleCategory::Misc,
            listener: None,
        }
    }
}

#[derive(Clone, Copy)]
enum Listener {
    Boolean(fn(bool)),
    Integer(fn(i32)),
}

impl Listener {
    fn call(self, raw: i32) -> i32 {
        match self {
            Self::Boolean(run) if raw == 0 || raw == 1 => run(raw != 0),
            Self::Integer(run) => run(raw),
            Self::Boolean(_) => return 0,
        }
        1
    }
}

macro_rules! observe {
    ($ty:ty, $variant:ident) => {
        impl GameRuleBuilder<$ty> {
            /// Run immediately when Fabric delivers an update, including from
            /// `/gamerule`. Only the new primitive value crosses into Rust.
            /// Read the starting value separately on server startup.
            pub fn on_change(mut self, run: fn($ty)) -> Self {
                if !fabric_bindings::CONTENT_RULE_CHANGE {
                    let _: Result<()> =
                        fabric_bindings::omitted("__rustfabric_use_v2[content.rule_change]__");
                }
                self.listener = Some(Listener::$variant(run));
                self
            }
        }
    };
}
observe!(bool, Boolean);
observe!(i32, Integer);

impl<T: RuleValue> GameRuleBuilder<T> {
    pub const fn category(mut self, category: RuleCategory) -> Self {
        self.category = category;
        self
    }

    /// Claim a key once in the common initializer. Minecraft uses this key in
    /// commands and world saves. Integer ranges require a lower and upper bound.
    pub fn register(self, key: &str) -> std::result::Result<GameRule<T>, RegistrationError> {
        if !fabric_bindings::CONTENT_RULES {
            let _: Result<()> = fabric_bindings::omitted("__rustfabric_use_v2[content.rules]__");
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
        self.stage(ItemKey::parse(key)?)
    }

    fn stage(self, key: ItemKey<'_>) -> std::result::Result<GameRule<T>, RegistrationError> {
        let Self {
            default,
            min,
            max,
            category,
            listener,
        } = self;
        let default = default.encode();
        if min >= max || !(min..=max).contains(&default) {
            return Err(RegistrationError::InvalidRuleRange { default, min, max });
        }
        let flags = T::KIND | ((category as u8) << 1) | (u8::from(listener.is_some()) << 4);
        let mut payload = [0; 12];
        for (part, value) in payload
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip([default, min, max])
        {
            part.copy_from_slice(&value.to_be_bytes());
        }
        let slot = BATCH.with(|batch| batch.push_record(key.as_str(), None, flags, &payload))?;
        if fabric_bindings::CONTENT_RULE_CHANGE
            && let Some(handler) = listener
        {
            PENDING.with_borrow_mut(|handlers| handlers.push((slot, handler)));
        }
        Ok(GameRule {
            slot,
            min,
            max,
            value: PhantomData,
        })
    }
}

impl<T: RuleValue> GameRule<T> {
    /// Read from the active world. No value is cached between callbacks.
    pub fn get(self, target: &impl RuleTarget) -> Result<T> {
        if !fabric_bindings::CONTENT_RULE_READ {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.rule_read]__");
        }
        target.access(|java, object| {
            let raw = java
                .env
                .call_static_method(
                    java.bridge,
                    jni_str!("ruleRead"),
                    jni_sig!("(Ljava/lang/Object;I)I"),
                    &[JValue::Object(object), JValue::Int(self.slot)],
                )?
                .i()?;
            T::decode(raw)
        })
    }

    /// Apply a value through the server's game rules on the owning thread.
    pub fn set(self, target: &impl RuleTarget, value: T) -> Result<RuleUpdate> {
        if !fabric_bindings::CONTENT_RULE_WRITE {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.rules.set.v1]__");
        }
        let raw = value.encode();
        if let Some(error) = self.reject(raw) {
            return Ok(error);
        }
        target.access(|java, object| {
            java.env
                .call_static_method(
                    java.bridge,
                    jni_str!("ruleWrite"),
                    jni_sig!("(Ljava/lang/Object;II)V"),
                    &[
                        JValue::Object(object),
                        JValue::Int(self.slot),
                        JValue::Int(raw),
                    ],
                )?
                .v()?;
            Ok(RuleUpdate::Applied)
        })
    }

    fn reject(self, value: i32) -> Option<RuleUpdate> {
        let Self { min, max, .. } = self;
        (!(min..=max).contains(&value)).then_some(RuleUpdate::OutOfRange { value, min, max })
    }
}

thread_local! {
    static BATCH: Batch = const { Batch::new() };
    static PENDING: RefCell<Vec<(i32, Listener)>> = const { RefCell::new(Vec::new()) };
}
static HANDLERS: OnceLock<Vec<(i32, Listener)>> = OnceLock::new();

pub(super) fn initialize(owner: &'static str, run: impl FnOnce() -> i32) -> i32 {
    Batch::initialize(&BATCH, owner, b"RFR1", || {
        if fabric_bindings::CONTENT_RULE_CHANGE {
            PENDING.with_borrow_mut(Vec::clear);
        }
        run()
    })
}

pub(super) fn take(out: &mut [u8]) -> i32 {
    let length = BATCH.with(|batch| batch.take(out));
    if length >= 0 && fabric_bindings::CONTENT_RULE_CHANGE {
        let handlers = PENDING.take();
        if !handlers.is_empty() && HANDLERS.set(handlers).is_err() {
            return -1;
        }
    }
    length
}

/// Called only by this mod's selected primitive Fabric adapter.
#[doc(hidden)]
pub fn changed(slot: i32, raw: i32) -> i32 {
    let Some(list) = HANDLERS.get() else {
        return 0;
    };
    dispatch(list, slot, raw)
}

fn dispatch(list: &[(i32, Listener)], slot: i32, raw: i32) -> i32 {
    let Ok(index) = list.binary_search_by_key(&slot, |entry| entry.0) else {
        return 0;
    };
    list[index].1.call(raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicI32, Ordering};

    #[test]
    fn validate_before_reserving_and_preserve_integer_extremes() {
        let key = ItemKey::parse("amber:limit").unwrap();
        assert_eq!(
            GameRule::boolean(true).stage(key),
            Err(RegistrationError::OutsideInitializer)
        );
        assert_eq!(
            initialize("amber", || {
                let other = ItemKey::parse("amberx:limit").unwrap();
                assert_eq!(
                    GameRule::boolean(false).stage(other),
                    Err(RegistrationError::ForeignNamespace)
                );
                for (default, min, max) in [(1, 2, 3), (2, 1, 1), (3, 2, 0), (3, -4, 2)] {
                    assert_eq!(
                        GameRule::integer(default, min, max).stage(key),
                        Err(RegistrationError::InvalidRuleRange { default, min, max })
                    );
                }
                let limit = GameRule::integer(i32::MIN, i32::MIN, i32::MAX)
                    .stage(key)
                    .unwrap();
                assert_eq!(limit.slot, 0);
                assert_eq!(limit.reject(i32::MIN), None);
                assert_eq!(limit.reject(i32::MAX), None);
                assert_eq!(
                    GameRule::boolean(true).stage(key),
                    Err(RegistrationError::Duplicate)
                );
                let second = GameRule::boolean(true)
                    .category(RuleCategory::Spawning)
                    .stage(ItemKey::parse("amber:x").unwrap())
                    .unwrap();
                assert_eq!(second.slot, 1);
                assert_eq!(
                    second.reject(2),
                    Some(RuleUpdate::OutOfRange {
                        value: 2,
                        min: 0,
                        max: 1
                    })
                );
                assert_eq!(initialize("amber", || 0), -2);
                0
            }),
            0
        );
        let mut bytes = [0; 64];
        assert_eq!(take(&mut bytes[..8]), -1);
        let length = take(&mut bytes);
        assert_eq!(&bytes[..length as usize],
            b"RFR1\0\x0bamber:limit\0\x80\0\0\0\x80\0\0\0\x7f\xff\xff\xff\0\x07amber:x\x07\0\0\0\x01\0\0\0\0\0\0\0\x01");
        assert_eq!(take(&mut bytes), -1);
    }

    #[test]
    fn invalid_or_unknown_changes_never_call_observers() {
        static OBSERVED: AtomicI32 = AtomicI32::new(-1);
        let listeners = [
            (
                0,
                Listener::Boolean(|value| OBSERVED.store(i32::from(value), Ordering::SeqCst)),
            ),
            (
                2,
                Listener::Integer(|value| OBSERVED.store(value, Ordering::SeqCst)),
            ),
        ];
        assert_eq!(dispatch(&listeners, -1, 0), 0);
        assert_eq!(dispatch(&listeners, 1, 0), 0);
        assert_eq!(dispatch(&listeners, 0, 2), 0);
        assert_eq!(OBSERVED.load(Ordering::SeqCst), -1);
        assert_eq!(dispatch(&listeners, 0, 1), 1);
        assert_eq!(OBSERVED.load(Ordering::SeqCst), 1);
        assert_eq!(dispatch(&listeners, 2, i32::MIN), 1);
        assert_eq!(OBSERVED.load(Ordering::SeqCst), i32::MIN);
    }

    #[test]
    fn failed_initializers_cannot_publish_rules() {
        let key = ItemKey::parse("amber:active").unwrap();
        assert_eq!(
            initialize("amber", || {
                GameRule::boolean(true).stage(key).unwrap();
                -1
            }),
            -1
        );
        let mut out = [0; 64];
        assert_eq!(take(&mut out), -1);
        assert_eq!(
            initialize("amber", || {
                GameRule::boolean(false).stage(key).unwrap();
                0
            }),
            0
        );
        assert_eq!(take(&mut out), 31);
        assert_eq!(out[18], 1);
        assert_eq!(&out[19..23], &[0; 4]);
    }
}
