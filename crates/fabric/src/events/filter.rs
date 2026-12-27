//! Predicates evaluated by the generated Fabric adapter before a native call.
//! Combine tests with &, | and !. Arbitrary Rust closures stay in Rust.
use super::program::{self, Code, Program};
use fabric_bindings::EventScreen;
use std::{
    marker::PhantomData,
    ops::{BitAnd, BitOr, Not},
};

/// A typed expression. Building a predicate performs no game access.
#[must_use]
pub struct Predicate<E>(PhantomData<fn() -> E>);

impl<E> Clone for Predicate<E> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<E> Copy for Predicate<E> {}

#[doc(hidden)]
pub struct And<L, R>(PhantomData<(L, R)>);
#[doc(hidden)]
pub struct Or<L, R>(PhantomData<(L, R)>);
#[doc(hidden)]
pub struct Negated<E>(PhantomData<E>);

impl<L: Program, R: Program> Program for And<L, R> {
    const CODE: Code = L::CODE.concat(R::CODE).token("and");
}
impl<L: Program, R: Program> Program for Or<L, R> {
    const CODE: Code = L::CODE.concat(R::CODE).token("or");
}
impl<E: Program> Program for Negated<E> {
    const CODE: Code = E::CODE.token("not");
}
impl<L, R> BitAnd<Predicate<R>> for Predicate<L> {
    type Output = Predicate<And<L, R>>;
    fn bitand(self, _: Predicate<R>) -> Self::Output {
        Predicate(PhantomData)
    }
}
impl<L, R> BitOr<Predicate<R>> for Predicate<L> {
    type Output = Predicate<Or<L, R>>;
    fn bitor(self, _: Predicate<R>) -> Self::Output {
        Predicate(PhantomData)
    }
}
impl<E> Not for Predicate<E> {
    type Output = Predicate<Negated<E>>;
    fn not(self) -> Self::Output {
        Predicate(PhantomData)
    }
}

/// Declare a read-only Java test for a server tick.
///
/// Supply a public class packaged by this mod and a public static Java method
/// with the exact signature `boolean method(MinecraftServer server)`. The
/// generated adapter invokes it directly on the server thread before dispatch.
/// The result is shared by listeners in this invocation only. Never mutate
/// the server or retain it beyond the call.
pub trait ServerTickPredicate: 'static {
    /// Fully qualified Java class name, using dots between packages.
    const CLASS: &'static str;
    /// Simple method name, without parentheses.
    const METHOD: &'static str;
}

/// Test the current GUI by its actual Minecraft screen type.
pub struct Screen;

#[doc(hidden)]
pub struct ScreenIs<T>(PhantomData<T>);
impl<T: EventScreen> Program for ScreenIs<T> {
    const CODE: Code = Code::screen(T::NAME);
}

impl Screen {
    pub const fn is<T: EventScreen>() -> Predicate<ScreenIs<T>> {
        Predicate(PhantomData)
    }
}

/// Read the player present at event entry. A missing player rejects all
/// positive player predicates. Use require_player() for a nonoptional view.
pub struct Player;

/// Window focus, connection mode and dimension tests.
pub struct Client;

macro_rules! predicate {
    ($owner:ident, $method:ident, $name:ident, $word:literal) => {
        #[doc(hidden)]
        pub struct $name;
        impl Program for $name {
            const CODE: Code = Code::word($word);
        }
        impl $owner {
            pub const fn $method() -> Predicate<$name> {
                Predicate(PhantomData)
            }
        }
    };
}

predicate!(Player, is_sneaking, Sneaking, "sneaking");
predicate!(Player, is_sprinting, Sprinting, "sprinting");
predicate!(Player, is_on_ground, Ground, "ground");
predicate!(Player, is_in_water, Water, "water");
predicate!(Player, is_creative, Creative, "creative");
predicate!(Player, is_spectator, Spectator, "spectator");
predicate!(Client, is_focused, Focused, "focused");
predicate!(Client, is_singleplayer, Singleplayer, "singleplayer");
predicate!(Client, is_multiplayer, Multiplayer, "multiplayer");
predicate!(Client, in_overworld, Overworld, "overworld");
predicate!(Client, in_nether, Nether, "nether");
predicate!(Client, in_end, TheEnd, "end");

mod sealed {
    pub trait Dimension {}
}
pub trait Dimension: sealed::Dimension + Program {}
macro_rules! dimension {
    ($($ty:ty),*) => {$(
        impl sealed::Dimension for $ty {}
        impl Dimension for $ty {}
    )*};
}
dimension!(Overworld, Nether, TheEnd);

/// A value observed in the generated adapter, scoped to the
/// current player. The first observation establishes the comparison baseline.
#[must_use]
pub struct Observed<T>(PhantomData<fn() -> T>);
impl<T> Copy for Observed<T> {}
impl<T> Clone for Observed<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl Player {
    /// Position in blocks as `[x, y, z]`. A change to any component's
    /// floating-point bits counts, including movement within a block.
    pub const fn position() -> Observed<program::Coordinates> {
        Observed(PhantomData)
    }

    /// Delta movement as `[x, y, z]`. Compare each component's exact bits.
    ///
    /// ```
    /// use fabric::{client::event::ClientTickEvents, event::filter::Player};
    /// let velocity = Player::velocity();
    /// ClientTickEvents::END_CLIENT_TICK.require_player()
    ///     .changed(velocity).snapshot(velocity)
    ///     .register(|[x, y, z]| { println!("Velocity {x}, {y}, {z}"); Ok(()) });
    /// ```
    pub const fn velocity() -> Observed<program::Velocity> {
        Observed(PhantomData)
    }

    /// Observe or snapshot health in points. Changes compare the exact
    /// floating-point bits, distinguishing signed zeros and NaN payloads.
    ///
    /// ```
    /// use fabric::{client::event::ClientTickEvents, event::filter::Player};
    /// ClientTickEvents::END_CLIENT_TICK.require_player()
    ///     .changed(Player::health()).snapshot(Player::health())
    ///     .register(|health| { println!("Health is now {health}"); Ok(()) });
    /// ```
    pub const fn health() -> Observed<program::Health> {
        Observed(PhantomData)
    }

    pub const fn selected_slot() -> Observed<program::Slot> {
        Observed(PhantomData)
    }
    pub const fn block_position() -> Observed<program::Position> {
        Observed(PhantomData)
    }
    pub const fn chunk_position() -> Observed<program::Chunk> {
        Observed(PhantomData)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::minecraft::client::gui::InventoryScreen;

    #[test]
    fn static_predicates_and_value_selectors_have_no_state() {
        let predicate = Screen::is::<InventoryScreen>()
            | (Player::is_sneaking() & Player::is_on_ground() & !Player::is_in_water());
        assert_eq!(std::mem::size_of_val(&predicate), 0);
        assert_eq!(std::mem::size_of_val(&Player::block_position()), 0);
    }
}
