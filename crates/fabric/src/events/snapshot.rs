//! Owned projections of the player at the start of a client tick. Rust retains
//! each selected value once in the event, independently of later mutations.
use super::{
    Key, Tick,
    client::ClientEvent,
    client_local,
    filter::{Observed, Player},
    program::{Capture, Coordinates, Health, Program, Registration, Step, Velocity},
};
use fabric_bindings::{EventSamples, InventorySnapshot};
use fabric_runtime::jni::errors::Result;
use std::marker::PhantomData;

#[cfg(feature = "async")]
mod asynchronous;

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

#[doc(hidden)]
#[derive(Clone, Copy)]
pub struct InventoryField;

impl Player {
    /// Owned slots in inventory order, including empty slots.
    #[must_use]
    pub const fn inventory() -> InventoryField {
        InventoryField
    }
}

macro_rules! field {
    ($selector:ty, $getter:ident, $output:ty, $mask:literal) => {
        impl sealed::Select for $selector {}
        impl Snapshot for $selector {
            type Output = $output;
            const FIELDS: u8 = $mask;
            fn read(values: &EventSamples) -> Result<Self::Output> {
                values.$getter()
            }
        }
    };
}

field!(InventoryField, inventory, InventorySnapshot, 1);
field!(Observed<Coordinates>, position, [f64; 3], 2);
field!(Observed<Velocity>, velocity, [f64; 3], 4);
field!(Observed<Health>, health, f32, 8);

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

type SnapshotState<P, S, Q> = PhantomData<fn() -> (P, S, Q)>;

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
pub struct SnapshotTick<
    const ID: i32,
    P,
    S,
    Q = (),
    const N: usize = 0,
    const D: bool = false,
    T = (),
>(SnapshotState<P, S, Q>, T);

impl<const ID: i32, P, S, Q, const N: usize, const D: bool, T: Copy> Copy
    for SnapshotTick<ID, P, S, Q, N, D, T>
{
}
impl<const ID: i32, P, S, Q, const N: usize, const D: bool, T: Copy> Clone
    for SnapshotTick<ID, P, S, Q, N, D, T>
{
    fn clone(&self) -> Self {
        *self
    }
}

impl<const ID: i32, P, const WORLD: bool> Tick<ID, ClientEvent, P, true, WORLD> {
    /// Replace the live callback argument with an owned value or tuple.
    pub const fn snapshot<S: Snapshot>(self, _: S) -> SnapshotTick<ID, P, S> {
        SnapshotTick(PhantomData, ())
    }
}

impl<const ID: i32, P: Program, S: Snapshot, Q, const N: usize, const D: bool, T>
    SnapshotTick<ID, P, S, Q, N, D, T>
{
    fn key<const ADMISSION: bool>() -> Key {
        Key {
            id: ID,
            label: Registration::<ID, Step<P, Capture<S, ADMISSION, D>>>::LABEL,
            group: Registration::<ID, Step<P, Capture<S, ADMISSION, D>>>::GROUP,
        }
    }
}

impl<const ID: i32, P: Program, S: Snapshot> SnapshotTick<ID, P, S> {
    /// Execute inline for a single ordinary listener. Multiple compatible
    /// listeners can consume the owned data on the Rayon pool.
    pub fn register(self, mut listener: impl FnMut(S::Output) -> Result<()> + Send + 'static) {
        Self::key::<false>().register(move |args| listener(S::read(&args.samples)?).map(|()| 0));
    }

    /// Consume this entry snapshot in order on the Minecraft thread.
    pub fn register_local(self, listener: impl Fn(S::Output) -> Result<()> + 'static) {
        client_local(Self::key::<false>(), move |args| {
            listener(S::read(&args.samples)?)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::client::ClientTickEvents;
    use super::*;

    fn key<const ID: i32, P: Program, S: Snapshot>(_: SnapshotTick<ID, P, S>) -> Key {
        SnapshotTick::<ID, P, S>::key::<false>()
    }

    #[test]
    fn health_is_both_a_change_key_and_a_snapshot_field() {
        fn select<S: Snapshot<Output = f32>>(field: S) -> Key {
            key(ClientTickEvents::END_CLIENT_TICK
                .require_player()
                .snapshot(field))
        }
        let health = Player::health();
        assert_eq!(std::mem::size_of_val(&health), 0);
        let plain = select(health);
        let event = ClientTickEvents::END_CLIENT_TICK.require_player();
        let changes = key(event.changed(health).snapshot(health));
        assert!(plain.label.contains("filter.38.player.snapshot_8"));
        assert!(changes.label.contains("filter.38.player.health.snapshot_8"));
    }

    #[test]
    fn vectors_reuse_the_snapshot_selector_and_field_order() {
        fn select<S: Snapshot<Output = [f64; 3]>>(field: S) -> Key {
            key(ClientTickEvents::END_CLIENT_TICK
                .require_player()
                .snapshot(field))
        }
        let position = Player::position();
        let velocity = Player::velocity();
        assert_eq!(std::mem::size_of_val(&(position, velocity)), 0);
        assert!(
            select(position)
                .label
                .contains("filter.38.player.snapshot_2")
        );
        assert!(
            select(velocity)
                .label
                .contains("filter.38.player.snapshot_4")
        );
        let event = ClientTickEvents::END_CLIENT_TICK.require_player();
        let moved = key(event.changed(position).snapshot((velocity, position)));
        let accelerated = key(event.changed(velocity).snapshot(velocity));
        assert!(
            moved
                .label
                .contains("filter.38.player.coordinates.snapshot_6")
        );
        assert!(
            accelerated
                .label
                .contains("filter.38.player.velocity.snapshot_4")
        );
    }

    #[test]
    fn tuple_order_changes_output_but_reuses_registration_group() {
        let event = ClientTickEvents::END_CLIENT_TICK.require_player();
        let first = event.snapshot((Player::health(), Player::velocity()));
        let second = event.snapshot((Player::velocity(), Player::health()));
        assert_eq!(std::mem::size_of_val(&first), 0);
        let first = key(first);
        let second = key(second);
        assert_eq!(first.label, second.label);
        assert_eq!(first.group, second.group);
    }
}
