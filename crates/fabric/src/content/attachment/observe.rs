//! Per-object notifications for server attachments. No player, world or
//! callback handle is stored in Rust per observed entity.

use super::{
    AttachmentOptions, AttachmentTarget, AttachmentValue, EntityAttachment, ItemKey,
    RegistrationError, decode,
};
use crate::Result;
use jni::{JValue, errors::Error, jni_sig, jni_str};
use std::{cell::RefCell, sync::OnceLock};

/// A Fabric `onAttachedSet` notification, after the value was set. Fabric
/// can fire for equal writes. Removal gives `None` as the new value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttachmentChange<T> {
    /// The current entity's UUID in Java's most-significant-then-least order.
    pub uuid: u128,
    pub before: Option<T>,
    pub after: Option<T>,
}

/// A typed subscription for a registered key. Only explicitly watched
/// objects send changes. Replacement entities must be watched separately
/// even when Fabric copies the value or the UUID stays the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttachmentObserver<T>(EntityAttachment<T>);

impl<T: AttachmentValue + 'static> EntityAttachment<T> {
    /// Register a single immutable notification handler during common init.
    /// Watching a live target is separate and must run on its server thread.
    ///
    /// ```no_run
    /// use fabric::content::{AttachmentOptions, EntityAttachment};
    /// use fabric::event::ServerPlayerEvents;
    ///
    /// fn register() {
    ///     let (score, changes) = EntityAttachment::<i32>::register_observed(
    ///         "amber:score", AttachmentOptions::new(), |event| {
    ///             println!("{:032x} {:?} -> {:?}", event.uuid, event.before, event.after);
    ///         },
    ///     ).unwrap();
    ///     ServerPlayerEvents::JOIN.register_local(move |player| {
    ///         changes.watch(player)?;
    ///         score.set(player, 1)?;
    ///         Ok(())
    ///     });
    /// }
    /// ```
    pub fn register_observed(
        name: &str,
        options: AttachmentOptions,
        listener: fn(AttachmentChange<T>),
    ) -> std::result::Result<(Self, AttachmentObserver<T>), RegistrationError> {
        if !fabric_bindings::CONTENT_ATTACHMENT_OBSERVE {
            // The key may still be read or written by a mod which never watches.
            let key = Self::register(name, options)?;
            return Ok((key, AttachmentObserver(key)));
        }
        stage(ItemKey::parse(name)?, options, listener)
    }
}

impl<T: AttachmentValue> AttachmentObserver<T> {
    /// Activate this callback for this instance. Returns false if already active.
    pub fn watch(self, target: &impl AttachmentTarget) -> Result<bool> {
        self.change(target, true)
    }

    /// Disable this callback. Returns false if not active. Re-enabling
    /// preserves the original position in Fabric's notification order.
    pub fn unwatch(self, target: &impl AttachmentTarget) -> Result<bool> {
        self.change(target, false)
    }

    fn change(self, target: &impl AttachmentTarget, active: bool) -> Result<bool> {
        if !fabric_bindings::CONTENT_ATTACHMENT_OBSERVE {
            return fabric_bindings::omitted(
                "__rustfabric_use_v2[content.attachments.observe.v1]__",
            );
        }
        target.access(|java, object| {
            let result = java
                .env
                .call_static_method(
                    java.bridge,
                    jni_str!("attachmentWatch"),
                    jni_sig!("(Ljava/lang/Object;IZ)I"),
                    &[
                        JValue::Object(object),
                        JValue::Int(self.0.slot),
                        JValue::Bool(active),
                    ],
                )?
                .i()?;
            match result {
                1 => Ok(true),
                0 => Ok(false),
                _ => Err(Error::WrongObjectType),
            }
        })
    }
}

type Notify = dyn Fn(u128, i64, i64) -> Result<()> + Send + Sync;
struct Listener {
    slot: i32,
    notify: Box<Notify>,
}

thread_local! { static PENDING: RefCell<Vec<Listener>> = const {RefCell::new(Vec::new())}; }
static HANDLERS: OnceLock<Vec<Listener>> = OnceLock::new();

pub(super) fn begin() {
    PENDING.with_borrow_mut(Vec::clear);
}

pub(super) fn publish() -> bool {
    let listeners = PENDING.take();
    listeners.is_empty() || HANDLERS.set(listeners).is_ok()
}

fn stage<T: AttachmentValue + 'static>(
    id: ItemKey<'_>,
    options: AttachmentOptions,
    callback: fn(AttachmentChange<T>),
) -> std::result::Result<(EntityAttachment<T>, AttachmentObserver<T>), RegistrationError> {
    let key = super::register(id, AttachmentOptions(options.0 | 8))?;
    let notify = Box::new(move |uuid, before, after| {
        callback(AttachmentChange {
            uuid,
            before: decode(before)?,
            after: decode(after)?,
        });
        Ok(())
    });
    PENDING.with_borrow_mut(|entries| {
        entries.push(Listener {
            slot: key.slot,
            notify,
        })
    });
    Ok((key, AttachmentObserver(key)))
}

fn dispatch(callbacks: &[Listener], slot: i32, msb: i64, lsb: i64, before: i64, after: i64) -> i32 {
    let Ok(i) = callbacks.binary_search_by_key(&slot, |handler| handler.slot) else {
        return 0;
    };
    let uuid = (u128::from(msb as u64) << 64) | u128::from(lsb as u64);
    i32::from((callbacks[i].notify)(uuid, before, after).is_ok())
}

/// Invoked only by the generated, panic-contained callback for this mod.
#[doc(hidden)]
pub fn changed(slot: i32, msb: i64, lsb: i64, before: i64, after: i64) -> i32 {
    HANDLERS.get().map_or(0, |handlers| {
        dispatch(handlers, slot, msb, lsb, before, after)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::attachment::{self, encode};

    #[test]
    fn listener_has_exact_type_and_slot_and_no_late_registrations() {
        let options = AttachmentOptions::new().persistent().copy_on_death();
        let name = ItemKey::parse("a:c").unwrap();
        assert_eq!(
            stage(name, options, |_: AttachmentChange<i32>| {}),
            Err(RegistrationError::OutsideInitializer)
        );
        thread_local! { static CHANGES: RefCell<Vec<AttachmentChange<i32>>>=const {RefCell::new(Vec::new())}; }
        let status = attachment::initialize("a", || {
            begin();
            let plain =
                attachment::register::<bool>(ItemKey::parse("a:a").unwrap(), options).unwrap();
            let (key, watch) = stage(name, options, |change| {
                CHANGES.with_borrow_mut(|list| list.push(change))
            })
            .unwrap();
            assert_eq!(watch.0, key);
            assert_eq!(key.slot, plain.slot + 1);
            assert_eq!(
                stage(name, options, |_: AttachmentChange<bool>| {}),
                Err(RegistrationError::Duplicate)
            );
            stage(
                ItemKey::parse("a:d").unwrap(),
                options,
                |change: AttachmentChange<bool>| {
                    assert_eq!(change.before, Some(false));
                    assert_eq!(change.after, None);
                },
            )
            .unwrap();
            0
        });
        assert_eq!(status, 0);
        let handlers = PENDING.take();
        assert_eq!(handlers.len(), 2);
        let mut wire = [0; 64];
        let n = attachment::take(&mut wire);
        assert_eq!(
            &wire[..n as usize],
            b"RFA1\0\x03a:a\x07\0\x03a:c\x0e\0\x03a:d\x0f"
        );
        assert_eq!(dispatch(&handlers, 0, 1, 2, 0, 0), 0);
        assert_eq!(
            dispatch(&handlers, 1, -1, i64::MIN, 0, encode(Some(i32::MIN))),
            1
        );
        assert_eq!(
            dispatch(&handlers, 1, -1, i64::MIN, encode(Some(i32::MAX)), 0),
            1
        );
        assert_eq!(dispatch(&handlers, 1, 0, 0, -1, 0), 0);
        assert_eq!(dispatch(&handlers, 2, 0, 0, encode(Some(false)), 0), 1);
        assert_eq!(dispatch(&handlers, 2, 0, 0, encode(Some(2)), 0), 0);
        assert_eq!(dispatch(&handlers, 3, 0, 0, 0, 0), 0);
        let uuid = (u128::from(u64::MAX) << 64) | (1u128 << 63);
        assert_eq!(
            CHANGES.take(),
            vec![
                AttachmentChange {
                    uuid,
                    before: None,
                    after: Some(i32::MIN)
                },
                AttachmentChange {
                    uuid,
                    before: Some(i32::MAX),
                    after: None
                }
            ]
        );
    }

    #[test]
    fn failures_never_cross_the_initializer_boundary() {
        let id = ItemKey::parse("a:c").unwrap();
        let mut buf = [0; 32];
        let failed = attachment::initialize("a", || {
            begin();
            stage(id, AttachmentOptions::new(), |_: AttachmentChange<i32>| {}).unwrap();
            -1
        });
        assert_eq!(failed, -1);
        assert_eq!(attachment::take(&mut buf), -1);
        assert_eq!(
            attachment::initialize("a", || {
                begin();
                assert!(PENDING.take().is_empty());
                0
            }),
            0
        );
        assert_eq!(attachment::take(&mut buf), 4);
    }
}
