//! Typed item data saved and synchronized with the individual stack.
//!
//! Register each key during common initialization on both endpoints. Keep its
//! type and namespace stable across saves. Values are visible to clients.
//!
//! ```no_run
//! use fabric::content::{ItemComponent, RegistrationError};
//! use fabric::minecraft::Player;
//!
//! fn register() -> Result<ItemComponent<i32>, RegistrationError> {
//!     ItemComponent::register("amber:uses")
//! }
//!
//! fn increment(uses: ItemComponent<i32>, player: &Player<'_, '_>) -> fabric::Result<()> {
//!     let inventory = player.inventory()?;
//!     let slot = inventory.selected_slot()?;
//!     let stack = inventory.stack(slot)?;
//!     let count = uses.get(&stack)?.unwrap_or(0);
//!     uses.set(player, slot, &stack, count.saturating_add(1))?;
//!     Ok(())
//! }
//! ```

use super::{
    ItemKey, RegistrationError,
    attachment::{decode, encode},
    batch::Batch,
};
use crate::{
    Result,
    item::ItemComponentContext,
    java::{JObject, Java},
    minecraft::{ItemStack, Player, ServerPlayer},
};
use jni::{JValue, jni_sig, jni_str, objects::Auto};
use std::marker::PhantomData;

/// Immutable values with both a save codec and a matching network codec.
/// Supported types are `i32` and `bool`.
pub use super::AttachmentValue as ComponentValue;

mod sealed {
    use super::*;
    pub trait Owner<'frame, 'local> {
        fn with_stack<R>(
            &self,
            expected: &ItemStack<'frame, 'local>,
            run: impl FnOnce(&mut Java<'_, 'local>, &JObject<'local>, &JObject<'local>) -> Result<R>,
        ) -> Result<R>;
    }
}

/// A player view from a local callback. Only a server player can commit a write.
pub trait ComponentOwner<'frame, 'local>: sealed::Owner<'frame, 'local> {}

macro_rules! owner {
    ($name:ident) => {
        impl<'frame, 'local> ComponentOwner<'frame, 'local> for $name<'frame, 'local> {}
        impl<'frame, 'local> sealed::Owner<'frame, 'local> for $name<'frame, 'local> {
            fn with_stack<R>(
                &self,
                expected: &ItemStack<'frame, 'local>,
                run: impl FnOnce(&mut Java<'_, 'local>, &JObject<'local>, &JObject<'local>) -> Result<R>,
            ) -> Result<R> {
                self.with_java_peer(expected, |java, player, stack| {
                    run(java, player.as_ref(), stack.as_ref())
                })
            }
        }
    };
}

owner!(Player);
owner!(ServerPlayer);

/// A typed reference to one registered item component. Copies hold only a
/// mod-local declaration slot, never a Java object or an inventory reference.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ItemComponent<T> {
    slot: i32,
    value: PhantomData<T>,
}

impl<T: ComponentValue> ItemComponent<T> {
    /// Declare a persistent, synchronized component in this mod's namespace.
    pub fn register(name: &str) -> std::result::Result<Self, RegistrationError> {
        if !fabric_bindings::CONTENT_COMPONENTS {
            let _: Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.components]__");
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
        register(ItemKey::parse(name)?)
    }

    /// Set this component on the item's default stack during
    /// [`DefaultItemComponentEvents::MODIFY`](crate::event::DefaultItemComponentEvents::MODIFY).
    /// Fabric applies listeners in registration order. Use the callback's
    /// borrowed context each time defaults load. Returns false for unknown
    /// items and air. A stack-specific override still takes precedence.
    pub fn set_default(
        self,
        context: &ItemComponentContext<'_, '_>,
        item: ItemKey<'_>,
        value: T,
    ) -> Result<bool> {
        self.modify_default(context, item, Some(value))
    }

    /// Clear this component from the item's defaults. The supplied context
    /// and return value follow [Self::set_default].
    pub fn remove_default(
        self,
        context: &ItemComponentContext<'_, '_>,
        item: ItemKey<'_>,
    ) -> Result<bool> {
        self.modify_default(context, item, None)
    }

    fn modify_default(
        self,
        context: &ItemComponentContext<'_, '_>,
        item: ItemKey<'_>,
        value: Option<T>,
    ) -> Result<bool> {
        if !fabric_bindings::CONTENT_COMPONENT_DEFAULT {
            return fabric_bindings::omitted(
                "__rustfabric_use_v2[content.components.default.v1]__",
            );
        }
        context.with_java(|java, object| {
            let id = Auto::new(java.env.new_string(item.as_str())?);
            java.env
                .call_static_method(
                    java.bridge,
                    jni_str!("componentDefault"),
                    jni_sig!("(Ljava/lang/Object;Ljava/lang/String;IJ)Z"),
                    &[
                        JValue::Object(object.as_ref()),
                        JValue::Object(&id),
                        JValue::Int(self.slot),
                        JValue::Long(encode(value)),
                    ],
                )?
                .z()
        })
    }

    /// Read a local view on either endpoint. Missing values, including those
    /// on empty stacks, are distinct from `Some(false)` and `Some(0)`.
    pub fn get(self, stack: &ItemStack<'_, '_>) -> Result<Option<T>> {
        if !fabric_bindings::CONTENT_COMPONENT_READ {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.component_read]__");
        }
        stack.with_java(|java, object| {
            decode(
                java.env
                    .call_static_method(
                        java.bridge,
                        jni_str!("componentRead"),
                        jni_sig!("(Ljava/lang/Object;I)J"),
                        &[JValue::Object(object.as_ref()), JValue::Int(self.slot)],
                    )?
                    .j()?,
            )
        })
    }

    /// Replace the value and return the previous value. The logical server
    /// verifies that this player's inventory still holds the same nonempty
    /// stack in `slot`. Use a local callback and two views from the same frame.
    pub fn set<'a, 'b>(
        self,
        owner: &impl ComponentOwner<'a, 'b>,
        slot: i32,
        expected: &ItemStack<'a, 'b>,
        value: T,
    ) -> Result<Option<T>> {
        self.replace(owner, slot, expected, Some(value))
    }

    /// Clear the value under the same ownership checks as [Self::set].
    pub fn remove<'a, 'b>(
        self,
        owner: &impl ComponentOwner<'a, 'b>,
        slot: i32,
        expected: &ItemStack<'a, 'b>,
    ) -> Result<Option<T>> {
        self.replace(owner, slot, expected, None)
    }

    fn replace<'a, 'b>(
        self,
        owner: &impl ComponentOwner<'a, 'b>,
        slot: i32,
        expected: &ItemStack<'a, 'b>,
        value: Option<T>,
    ) -> Result<Option<T>> {
        if !fabric_bindings::CONTENT_COMPONENT_WRITE {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.components.set.v1]__");
        }
        owner.with_stack(expected, |java, player, stack| {
            decode(
                java.env
                    .call_static_method(
                        java.bridge,
                        jni_str!("componentWrite"),
                        jni_sig!("(Ljava/lang/Object;ILjava/lang/Object;IJ)J"),
                        &[
                            JValue::Object(player),
                            JValue::Int(slot),
                            JValue::Object(stack),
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
    Batch::initialize(&BATCH, owner, b"RFP1", run)
}

fn register<T: ComponentValue>(
    key: ItemKey<'_>,
) -> std::result::Result<ItemComponent<T>, RegistrationError> {
    BATCH
        .with(|batch| batch.push(key.as_str(), None, T::KIND))
        .map(|slot| ItemComponent {
            slot,
            value: PhantomData,
        })
}

pub(super) fn take(out: &mut [u8]) -> i32 {
    BATCH.with(|batch| batch.take(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn component_keys_belong_to_one_owner_and_keep_their_declared_type() {
        let a = ItemKey::parse("a:x").unwrap();
        let b = ItemKey::parse("a:y").unwrap();
        let foreign = ItemKey::parse("b:x").unwrap();
        let mut out = [0; 32];
        assert_eq!(
            register::<bool>(a),
            Err(RegistrationError::OutsideInitializer)
        );
        assert_eq!(
            initialize("a", || {
                register::<i32>(b).unwrap();
                -1
            }),
            -1
        );
        assert_eq!(take(&mut out), -1);
        assert_eq!(
            initialize("a", || {
                assert_eq!(
                    register::<i32>(foreign),
                    Err(RegistrationError::ForeignNamespace)
                );
                assert_eq!(register::<bool>(a).unwrap().slot, 0);
                assert_eq!(register::<i32>(a), Err(RegistrationError::Duplicate));
                assert_eq!(register::<i32>(b).unwrap().slot, 1);
                0
            }),
            0
        );
        assert_eq!(
            register::<i32>(a),
            Err(RegistrationError::OutsideInitializer)
        );
        let n = take(&mut out);
        assert_eq!(&out[..n as usize], b"RFP1\0\x03a:x\x01\0\x03a:y\0");
        assert_eq!(take(&mut out), -1);
    }
}
