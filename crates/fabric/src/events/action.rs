//! Immutable interaction inputs support eligibility checks before dispatch.
//! A callback may change any live world data, so those reads stay ordered.
use super::{
    Key,
    program::{Code, Program, Registration},
};
use std::{marker::PhantomData, ops::Deref};

const ANY: u8 = 0;
const CLIENT: u8 = 1;
const SERVER: u8 = 2;
const MAIN: u8 = 1;
const OFF: u8 = 2;

pub(super) trait Source<const ID: i32, const SIDE: u8, const HAND: u8>: 'static {
    const EVENT: &'static Self;
}

/// Select a logical side or hand on a player interaction. Both filters
/// leave the ordinary listener signature and continuation rule untouched.
///
/// ```
/// use fabric::{event::AttackBlockCallback, minecraft::InteractionResult};
/// AttackBlockCallback::EVENT.server_side().main_hand().register_local(
///     |_player, _level, _hand, _pos, _face| Ok(InteractionResult::Pass),
/// );
/// ```
///
/// A side or hand can be chosen only once.
///
/// ```compile_fail
/// use fabric::event::UseItemCallback;
/// let _ = UseItemCallback::EVENT.server_side().client_side();
/// ```
///
/// ```compile_fail
/// use fabric::event::UseBlockCallback;
/// let _ = UseBlockCallback::EVENT.off_hand().main_hand();
/// ```
#[must_use]
pub struct Action<const ID: i32, E, const SIDE: u8 = ANY, const HAND: u8 = ANY>(
    PhantomData<fn() -> E>,
);

impl<const ID: i32, E, const S: u8, const H: u8> Copy for Action<ID, E, S, H> {}
impl<const ID: i32, E, const S: u8, const H: u8> Clone for Action<ID, E, S, H> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<const ID: i32, E, const S: u8, const H: u8> Action<ID, E, S, H> {
    pub(super) const fn new() -> Self {
        Self(PhantomData)
    }
}

impl<const ID: i32, E, const H: u8> Action<ID, E, ANY, H> {
    /// Only the logical server, including a single-player integrated server.
    pub const fn server_side(self) -> Action<ID, E, SERVER, H> {
        Action::new()
    }

    /// Only the logical client. An integrated server has a distinct level.
    pub const fn client_side(self) -> Action<ID, E, CLIENT, H> {
        Action::new()
    }
}

impl<const ID: i32, E, const S: u8> Action<ID, E, S, ANY> {
    pub const fn main_hand(self) -> Action<ID, E, S, MAIN> {
        Action::new()
    }

    pub const fn off_hand(self) -> Action<ID, E, S, OFF> {
        Action::new()
    }
}

impl<const ID: i32, E: Source<ID, S, H>, const S: u8, const H: u8> Deref for Action<ID, E, S, H> {
    type Target = E;
    fn deref(&self) -> &E {
        E::EVENT
    }
}

struct Scope<const SIDE: u8, const HAND: u8>;

impl<const S: u8, const H: u8> Program for Scope<S, H> {
    // Equivalent registrations have one marker regardless of builder order.
    const CODE: Code = Code::word(match (S, H) {
        (ANY, ANY) => "",
        (CLIENT, ANY) => "client",
        (SERVER, ANY) => "server",
        (ANY, MAIN) => "main",
        (ANY, OFF) => "off",
        (CLIENT, MAIN) => "client.main",
        (CLIENT, OFF) => "client.off",
        (SERVER, MAIN) => "server.main",
        (SERVER, OFF) => "server.off",
        _ => panic!("invalid interaction filter"),
    });
}

pub(super) const fn key<const ID: i32, const S: u8, const H: u8>(plain: &'static str) -> Key {
    if S == ANY && H == ANY {
        Key::new(ID, plain)
    } else {
        Key {
            id: ID,
            label: Registration::<ID, Scope<S, H>>::LABEL,
            group: Registration::<ID, Scope<S, H>>::GROUP,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::server::UseItemCallback;

    #[test]
    fn both_orders_share_zero_sized_scope_and_metadata() {
        let event = UseItemCallback::EVENT;
        let left = event.server_side().main_hand();
        let right = event.main_hand().server_side();
        assert_eq!(std::mem::size_of_val(&left), 0);
        assert_eq!((*left).0.label, (*right).0.label);
        assert_eq!((*left).0.group, (*right).0.group);
        assert_eq!((*event).0.group, 0);
        assert_ne!((*left).0.group, (*event).0.group);
    }
}
