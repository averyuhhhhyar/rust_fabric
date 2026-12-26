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

pub(super) trait Source<
    const ID: i32,
    const SIDE: u8,
    const HAND: u8,
    const HELD: bool,
    const SLOT: u16,
>: 'static
{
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
pub struct Action<
    const ID: i32,
    E,
    const SIDE: u8 = ANY,
    const HAND: u8 = ANY,
    const HELD: bool = false,
    const SLOT: u16 = 0,
>(PhantomData<fn() -> E>);

impl<const ID: i32, E, const S: u8, const H: u8, const HELD: bool, const SLOT: u16> Copy
    for Action<ID, E, S, H, HELD, SLOT>
{
}
impl<const ID: i32, E, const S: u8, const H: u8, const HELD: bool, const SLOT: u16> Clone
    for Action<ID, E, S, H, HELD, SLOT>
{
    fn clone(&self) -> Self {
        *self
    }
}

impl<const ID: i32, E, const S: u8, const H: u8, const HELD: bool, const SLOT: u16>
    Action<ID, E, S, H, HELD, SLOT>
{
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

impl<const ID: i32, E, const S: u8, const HELD: bool, const SLOT: u16>
    Action<ID, E, S, ANY, HELD, SLOT>
{
    pub const fn main_hand(self) -> Action<ID, E, S, MAIN, HELD, SLOT> {
        Action::new()
    }

    pub const fn off_hand(self) -> Action<ID, E, S, OFF, HELD, SLOT> {
        Action::new()
    }
}

impl<
    const ID: i32,
    E: Source<ID, S, H, HELD, SLOT>,
    const S: u8,
    const H: u8,
    const HELD: bool,
    const SLOT: u16,
> Deref for Action<ID, E, S, H, HELD, SLOT>
{
    type Target = E;
    fn deref(&self) -> &E {
        E::EVENT
    }
}

struct Scope<const SIDE: u8, const HAND: u8, const HELD: bool, const SLOT: u16>;

impl<const S: u8, const H: u8, const HELD: bool, const SLOT: u16> Program
    for Scope<S, H, HELD, SLOT>
{
    // Equivalent registrations have one marker regardless of builder order.
    const CODE: Code = {
        let code = Code::word(match (S, H) {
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
        if HELD {
            code.token("held_").decimal(SLOT as u32)
        } else {
            code
        }
    };
}

pub(super) const fn key<
    const ID: i32,
    const S: u8,
    const H: u8,
    const HELD: bool,
    const SLOT: u16,
>(
    plain: &'static str,
) -> Key {
    if S == ANY && H == ANY {
        Key::new(ID, plain)
    } else {
        Key {
            id: ID,
            label: Registration::<ID, Scope<S, H, HELD, SLOT>>::LABEL,
            group: Registration::<ID, Scope<S, H, HELD, SLOT>>::GROUP,
        }
    }
}

/// One mod-local list of item keys published for each player. Distinct
/// numeric slots represent independent lists. Two handles for the same
/// slot share the player's current list.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HeldItems<const SLOT: u16>;

impl<const SLOT: u16> HeldItems<SLOT> {
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl<const ID: i32, E, const H: u8> Action<ID, E, SERVER, H> {
    /// Run when the event's entry stack belongs to this player's published
    /// list. Unpublished, stale or unavailable entries admit the callback.
    /// Check permissions and the live stack before applying a mutation.
    ///
    /// ```
    /// use fabric::{event::{HeldItems,AttackBlockCallback},minecraft::InteractionResult};
    /// static TOOLS: HeldItems<1> = HeldItems::new();
    /// AttackBlockCallback::EVENT.server_side().main_hand().held_in(&TOOLS)
    ///     .register_local(|_player,_level,_hand,_pos,_face| Ok(InteractionResult::Pass));
    /// ```
    ///
    /// A server-side list cannot filter client events.
    ///
    /// ```compile_fail
    /// use fabric::event::{HeldItems,UseItemCallback};
    /// let _ = UseItemCallback::EVENT.client_side().held_in(&HeldItems::<1>::new());
    /// ```
    pub const fn held_in<const SLOT: u16>(
        self,
        _: &HeldItems<SLOT>,
    ) -> Action<ID, E, SERVER, H, true, SLOT> {
        Action::new()
    }
}

#[cfg(test)]
mod tests {
    use super::super::server::UseItemCallback;

    #[test]
    fn held_lists_preserve_order_independent_metadata_and_slot_identity() {
        let item = UseItemCallback::EVENT;
        let tools = super::HeldItems::<1>::new();
        let left = item.server_side().main_hand().held_in(&tools);
        let right = item.server_side().held_in(&tools).main_hand();
        let other = item
            .main_hand()
            .server_side()
            .held_in(&super::HeldItems::<2>::new());
        assert_eq!(std::mem::size_of_val(&left), 0);
        assert_eq!((*left).0.label, (*right).0.label);
        assert!((*left).0.label.contains("server.main.held_1"));
        // During discovery every filtered group has the same sentinel.
        // The selected library assigns distinct groups from these labels.
        assert_ne!((*left).0.label, (*other).0.label);
        assert!((*other).0.label.contains("server.main.held_2"));
    }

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
