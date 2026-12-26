//! Owned projections of the player at the start of a client tick. Rust retains
//! each selected value once in the event, independently of later mutations.
use super::{
    Key, Tick,
    client::ClientEvent,
    client_local,
    filter::Player,
    program::{Capture, Program, Registration, Step},
};
use fabric_bindings::{EventSamples, InventorySnapshot};
use fabric_runtime::jni::errors::Result;
use std::marker::PhantomData;

mod sealed {
    pub trait Select {}
}

/// A field or tuple of fields copied by a generated Java adapter.
pub trait Snapshot: sealed::Select + Copy + 'static {
    type Output: Send + 'static;
    #[doc(hidden)]
    const FIELDS: u8;
    #[doc(hidden)]
    fn read(values: &EventSamples) -> Result<Self::Output>;
}

macro_rules! field {
    ($selector:ident, $getter:ident, $output:ty, $mask:literal, $description:literal) => {
        #[doc(hidden)]
        #[derive(Clone, Copy)]
        pub struct $selector;
        impl sealed::Select for $selector {}
        impl Snapshot for $selector {
            type Output = $output;
            const FIELDS: u8 = $mask;
            fn read(values: &EventSamples) -> Result<Self::Output> {
                values.$getter()
            }
        }
        impl Player {
            #[doc = $description]
            #[must_use]
            pub const fn $getter() -> $selector {
                $selector
            }
        }
    };
}

field!(
    InventoryField,
    inventory,
    InventorySnapshot,
    1,
    "Owned slots in inventory order, including empty slots."
);
field!(
    PositionField,
    position,
    [f64; 3],
    2,
    "Position in blocks as [x, y, z]."
);
field!(
    VelocityField,
    velocity,
    [f64; 3],
    4,
    "Delta movement as [x, y, z]."
);
field!(
    HealthField,
    health,
    f32,
    8,
    "Current health in health points."
);

macro_rules! tuple {
    ($($element:ident),+) => {
        impl<$($element: Snapshot),+> sealed::Select for ($($element,)+) {}
        impl<$($element: Snapshot),+> Snapshot for ($($element,)+) {
            type Output = ($($element::Output,)+);
            const FIELDS: u8 = {
                let mut fields = 0;
                $(
                    assert!(fields & $element::FIELDS == 0, "duplicate player snapshot selector");
                    fields |= $element::FIELDS;
                )+
                fields
            };
            fn read(values: &EventSamples) -> Result<Self::Output> {
                Ok(($($element::read(values)?,)+))
            }
        }
    };
}
tuple!(A, B);
tuple!(A, B, C);
tuple!(A, B, C, D);

/// Select only the owned fields a callback needs. The selected data is read
/// once before any Rust callback, even if several callbacks request it.
///
/// ```
/// use fabric::{client::event::ClientTickEvents, event::filter::Player};
/// ClientTickEvents::END_CLIENT_TICK
///     .require_player()
///     .every::<20>()
///     .snapshot((Player::position(), Player::velocity(), Player::health()))
///     .register(|(position, velocity, health)| {
///         println!("{position:?} {velocity:?} {health}");
///         Ok(())
///     });
/// ```
///
/// A player snapshot requires a non-null entry player.
///
/// ```compile_fail
/// use fabric::{client::event::ClientTickEvents, event::filter::Player};
/// let _ = ClientTickEvents::END_CLIENT_TICK.snapshot(Player::position());
/// ```
///
/// A selector can occur once, including inside nested tuples.
///
/// ```compile_fail
/// use fabric::event::{Snapshot, filter::Player};
/// const fn mask<S: Snapshot>(_: S) -> u8 { S::FIELDS }
/// const _: u8 = mask((Player::health(), (Player::velocity(), Player::health())));
/// ```
#[must_use]
pub struct SnapshotTick<const ID: i32, P, S>(PhantomData<fn() -> (P, S)>);

impl<const ID: i32, P, S> Copy for SnapshotTick<ID, P, S> {}
impl<const ID: i32, P, S> Clone for SnapshotTick<ID, P, S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<const ID: i32, P, const WORLD: bool> Tick<ID, ClientEvent, P, true, WORLD> {
    /// Replace the live callback argument with an owned value or tuple.
    pub const fn snapshot<S: Snapshot>(self, _: S) -> SnapshotTick<ID, P, S> {
        SnapshotTick(PhantomData)
    }
}

impl<const ID: i32, P: Program, S: Snapshot> SnapshotTick<ID, P, S> {
    fn key(self) -> Key {
        Key {
            id: ID,
            label: Registration::<ID, Step<P, Capture<S>>>::LABEL,
            group: Registration::<ID, Step<P, Capture<S>>>::GROUP,
        }
    }

    /// Execute inline for a single ordinary listener. Multiple compatible
    /// listeners can consume the owned data on the Rayon pool.
    pub fn register(self, mut listener: impl FnMut(S::Output) -> Result<()> + Send + 'static) {
        self.key()
            .register(move |args| listener(S::read(&args.samples)?).map(|()| 0));
    }

    /// Consume this entry snapshot in order on the Minecraft thread.
    pub fn register_local(self, listener: impl Fn(S::Output) -> Result<()> + 'static) {
        client_local(self.key(), move |args| listener(S::read(&args.samples)?));
    }

    #[cfg(feature = "async")]
    /// Start one Tokio future and skip new work until it finishes.
    pub fn register_async<Fut: Future<Output = ()> + Send + 'static>(
        self,
        work: impl Fn(S::Output) -> Fut + Send + Sync + 'static,
    ) -> std::io::Result<()> {
        let task = crate::asynchronous::Task::new(work)?;
        let cancel = std::sync::Arc::clone(&task);
        super::client::ClientLifecycleEvents::CLIENT_STOPPING.register_local(move |_| {
            cancel.cancel();
            Ok(())
        });
        client_local(self.key(), move |args| {
            task.run(|| S::read(&args.samples).map(Some))
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::client::ClientTickEvents;
    use super::*;

    #[test]
    fn tuple_order_changes_output_but_reuses_registration_group() {
        let event = ClientTickEvents::END_CLIENT_TICK.require_player();
        let first = event.snapshot((Player::health(), Player::velocity()));
        let second = event.snapshot((Player::velocity(), Player::health()));
        assert_eq!(std::mem::size_of_val(&first), 0);
        let first = first.key();
        let second = second.key();
        assert_eq!(first.label, second.label);
        assert_eq!(first.group, second.group);
    }
}
