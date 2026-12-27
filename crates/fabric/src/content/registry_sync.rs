//! Observe additions and raw ID remaps of built-in registries.
//!
//! Register in common initialization. One Fabric listener per subscribed
//! registry and event runs on the calling thread, in both physical environments.
//! Additions start when the adapter is installed, before this mod registers its
//! content. Earlier records are **not** replayed. Fabric can report an addition
//! again when it restores a registry after disconnect. Remaps usually happen on
//! the client when connecting to or leaving a server.
//!
//! Save the qualified identifier for lasting identity. A raw ID is a slot in
//! one registry at one instant, not a snapshot index or a stable network ID.
//!
//! ```no_run
//! use fabric::content::registry_sync::{Registries, RegistryEntryAddedCallback};
//!
//! RegistryEntryAddedCallback::event(Registries::ITEM)
//!     .register(|_, added| {
//!         println!("{} is now at {}", added.key.as_str(), added.raw_id);
//!         Ok(())
//!     })?;
//! # Ok::<_, fabric::content::RegistrationError>(())
//! ```

use super::{EntryKey, RegistrationError, tags::registry};
use crate::{
    Result,
    java::{JObject, Java},
};
use jni::{
    JValue,
    errors::Error,
    jni_sig, jni_str,
    objects::{Auto, JIntArray, JString},
};
use std::{cell::RefCell, marker::PhantomData, sync::OnceLock};

/// A registry token carries no JNI reference or world state.
pub struct Registry<T>(PhantomData<T>);

pub struct Registries;
impl Registries {
    pub const ITEM: Registry<registry::Item> = Registry(PhantomData);
    pub const BLOCK: Registry<registry::Block> = Registry(PhantomData);
    pub const FLUID: Registry<registry::Fluid> = Registry(PhantomData);
    pub const ENTITY_TYPE: Registry<registry::EntityType> = Registry(PhantomData);
}

/// The object and its identifier are borrowed for this invocation only.
pub struct EntryAdded<'a, 'local, T> {
    /// The exact Fabric value. Treat negative slots as unavailable, notably
    /// when an unmapped client entry is restored.
    pub raw_id: i32,
    pub key: EntryKey<'a, T>,
    pub object: &'a JObject<'local>,
}

/// An immutable callback-scoped map. Both lookups use Fabric's supplied
/// mapping, not a potentially different registry after another remap.
pub struct RemapState<'a, 'local, T> {
    raw: &'a JObject<'local>,
    pairs: &'a [i32],
    marker: PhantomData<T>,
}

impl<'local, T> RemapState<'_, 'local, T> {
    /// Iterate (old, new) entries in the supplied map's order. Unchanged IDs
    /// can be present. Absence does not imply an identity mapping.
    pub fn raw_id_changes(&self) -> impl ExactSizeIterator<Item = (i32, i32)> + '_ {
        self.pairs
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| (pair[0], pair[1]))
    }

    pub fn id_from_old(&self, java: &mut Java<'_, 'local>, id: i32) -> Result<Option<String>> {
        self.lookup(java, id, true)
    }

    pub fn id_from_new(&self, java: &mut Java<'_, 'local>, id: i32) -> Result<Option<String>> {
        self.lookup(java, id, false)
    }

    fn lookup(&self, java: &mut Java<'_, 'local>, id: i32, old: bool) -> Result<Option<String>> {
        let env = &mut *java.env;
        let method = if old {
            jni_str!("getIdFromOld")
        } else {
            jni_str!("getIdFromNew")
        };
        let value = Auto::new(
            env.call_method(
                self.raw,
                method,
                jni_sig!("(I)Lnet/minecraft/resources/Identifier;"),
                &[JValue::Int(id)],
            )?
            .l()?,
        );
        if value.is_null() {
            return Ok(None);
        }
        let text = env
            .call_method(
                &*value,
                jni_str!("toString"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        let text = Auto::new(env.cast_local::<JString>(text)?);
        text.try_to_string(env).map(Some)
    }
}

pub struct RegistryEntryAddedCallback;
pub struct RegistryIdRemapCallback;
pub struct AddEvent<T>(PhantomData<T>);
pub struct RemapEvent<T>(PhantomData<T>);
impl RegistryEntryAddedCallback {
    pub const fn event<T>(_: Registry<T>) -> AddEvent<T> {
        AddEvent(PhantomData)
    }
}
impl RegistryIdRemapCallback {
    pub const fn event<T>(_: Registry<T>) -> RemapEvent<T> {
        RemapEvent(PhantomData)
    }
}

type Added =
    Box<dyn for<'l> Fn(&mut Java<'_, 'l>, i32, &str, &JObject<'l>) -> Result<()> + Send + Sync>;
type Remapped =
    Box<dyn for<'l> Fn(&mut Java<'_, 'l>, &JObject<'l>, &[i32]) -> Result<()> + Send + Sync>;

#[derive(Default)]
struct Listeners {
    added: [Vec<Added>; 4],
    remapped: [Vec<Remapped>; 4],
}

type Registration = std::result::Result<(), RegistrationError>;
thread_local! {
    static PENDING: RefCell<Option<Listeners>> = const { RefCell::new(None) };
}
static ACTIVE: OnceLock<Listeners> = OnceLock::new();

fn stage(push: impl FnOnce(&mut Listeners)) -> Registration {
    PENDING.with_borrow_mut(|pending| {
        push(
            pending
                .as_mut()
                .ok_or(RegistrationError::OutsideInitializer)?,
        );
        Ok(())
    })
}

macro_rules! events {
    ($ty:ident, $idx:literal, $name:literal, $add:ident, $remap:ident) => {
        impl AddEvent<registry::$ty> {
            /// Subscribe on the common initializer thread.
            pub fn register(
                self,
                listener: impl for<'l> Fn(
                    &mut Java<'_, 'l>,
                    EntryAdded<'_, 'l, registry::$ty>,
                ) -> Result<()>
                + Send
                + Sync
                + 'static,
            ) -> Registration {
                if !fabric_bindings::$add {
                    let _: Result<()> = fabric_bindings::omitted(concat!(
                        "__rustfabric_use_v2[content.sync_add_",
                        $name,
                        "]__"
                    ));
                    return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
                }
                stage(|pending| {
                    pending.added[$idx].push(Box::new(move |java, raw_id, id, object| {
                        listener(
                            java,
                            EntryAdded {
                                raw_id,
                                key: EntryKey::from_registry(id),
                                object,
                            },
                        )
                    }))
                })
            }
        }
        impl RemapEvent<registry::$ty> {
            /// Subscribe on the common initializer thread.
            pub fn register(
                self,
                listener: impl for<'l> Fn(
                    &mut Java<'_, 'l>,
                    RemapState<'_, 'l, registry::$ty>,
                ) -> Result<()>
                + Send
                + Sync
                + 'static,
            ) -> Registration {
                if !fabric_bindings::$remap {
                    let _: Result<()> = fabric_bindings::omitted(concat!(
                        "__rustfabric_use_v2[content.sync_remap_",
                        $name,
                        "]__"
                    ));
                    return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
                }
                stage(|pending| {
                    pending.remapped[$idx].push(Box::new(move |java, raw, pairs| {
                        listener(
                            java,
                            RemapState {
                                raw,
                                pairs,
                                marker: PhantomData,
                            },
                        )
                    }))
                })
            }
        }
    };
}

events!(Item, 0, "item", SYNC_ADD_ITEM, SYNC_REMAP_ITEM);
events!(Block, 1, "block", SYNC_ADD_BLOCK, SYNC_REMAP_BLOCK);
events!(Fluid, 2, "fluid", SYNC_ADD_FLUID, SYNC_REMAP_FLUID);
events!(
    EntityType,
    3,
    "entity_type",
    SYNC_ADD_ENTITY_TYPE,
    SYNC_REMAP_ENTITY_TYPE
);

pub(super) fn initialize(run: impl FnOnce() -> i32) -> i32 {
    if ACTIVE.get().is_some() || PENDING.with_borrow(Option::is_some) {
        return -1;
    }
    PENDING.set(Some(Listeners::default()));
    // The initializer converts panics to a negative status.
    let status = run();
    let Some(pending) = PENDING.take() else {
        return -1;
    };
    if status >= 0 && ACTIVE.set(pending).is_err() {
        return -1;
    }
    status
}

/// Called once at bridge installation. Runtime branches can leave a linked
/// registration unused; only attach adapters for listeners actually registered.
#[doc(hidden)]
pub fn mask() -> i32 {
    let Some(listeners) = ACTIVE.get() else {
        return -1;
    };
    let mut bits = 0;
    for i in 0..4 {
        bits |= i32::from(!listeners.added[i].is_empty()) << i;
        bits |= i32::from(!listeners.remapped[i].is_empty()) << (i + 4);
    }
    bits
}

#[doc(hidden)]
pub fn added<'l>(
    java: &mut Java<'_, 'l>,
    kind: i32,
    raw: i32,
    id: &str,
    object: JObject<'l>,
) -> Result<i32> {
    let handlers = ACTIVE
        .get()
        .and_then(|s| s.added.get(kind as usize))
        .ok_or(Error::WrongObjectType)?;
    if handlers.is_empty() || id.is_empty() || object.is_null() {
        return Err(Error::WrongObjectType);
    }
    for handler in handlers {
        handler(java, raw, id, &object)?;
    }
    Ok(1)
}

#[doc(hidden)]
pub fn remapped<'l>(
    java: &mut Java<'_, 'l>,
    kind: i32,
    state: JObject<'l>,
    changes: JObject<'l>,
) -> Result<i32> {
    let handlers = ACTIVE
        .get()
        .and_then(|s| s.remapped.get(kind as usize))
        .ok_or(Error::WrongObjectType)?;
    if handlers.is_empty() || state.is_null() || changes.is_null() {
        return Err(Error::WrongObjectType);
    }
    let array = Auto::new(java.env.cast_local::<JIntArray>(changes)?);
    let len = array.len(java.env)?;
    if len > 2 * 1_048_576 || !len.is_multiple_of(2) {
        return Err(Error::WrongObjectType);
    }
    let mut pairs = vec![0; len];
    array.get_region(java.env, 0, &mut pairs)?;
    for handler in handlers {
        handler(java, &state, &pairs)?;
    }
    Ok(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_publish_committed_common_handlers_in_the_calling_thread() {
        assert_eq!(mask(), -1);
        assert_eq!(
            stage(|_| panic!()),
            Err(RegistrationError::OutsideInitializer)
        );
        let register = || {
            stage(|next| {
                next.added[1].push(Box::new(|_, _, _, _| Ok(())));
                next.remapped[2].push(Box::new(|_, _, _| Ok(())));
            })
            .unwrap();
        };
        assert_eq!(
            initialize(|| {
                register();
                -2
            }),
            -2
        );
        assert_eq!(mask(), -1);
        assert_eq!(
            initialize(|| {
                assert_eq!(initialize(|| unreachable!()), -1);
                assert_eq!(
                    std::thread::spawn(|| stage(|_| panic!())).join().unwrap(),
                    Err(RegistrationError::OutsideInitializer)
                );
                register();
                register();
                0
            }),
            0
        );
        assert_eq!(mask(), 2 | 64);
        assert_eq!(ACTIVE.get().unwrap().added[1].len(), 2);
        assert_eq!(initialize(|| unreachable!()), -1);
        assert_eq!(
            stage(|_| panic!()),
            Err(RegistrationError::OutsideInitializer)
        );
    }
}
