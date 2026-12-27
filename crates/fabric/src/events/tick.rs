//! Compile-time tick builders. The unfiltered handle dereferences to its
//! generated event type and keeps the ordinary registration API unchanged.
use super::{
    Key, client, client_local,
    filter::{self, Dimension, Observed, Predicate},
    program::*,
    server, shared_local,
};
use fabric_bindings::{ClientLevel, LocalPlayer, Minecraft, MinecraftServer, ServerLevel, Stored};
use fabric_runtime::jni::errors::{Error, Result};
use std::{marker::PhantomData, ops::Deref};

/// Generated for each actual tick event. The identifier is part of the type
/// so helpers in another crate can instantiate distinct retained registrations.
pub(super) trait Source<const ID: i32>: 'static {
    const EVENT: &'static Self;
}

/// Static notification policy. Every operation returns a new zero-sized type.
/// Only registration consults the selected method table.
///
/// A changed player value requires a non-null entry player.
///
/// ```compile_fail
/// use fabric::{client::event::ClientTickEvents, event::filter::Player};
/// ClientTickEvents::END_CLIENT_TICK.changed(Player::selected_slot()).register(|_| Ok(()));
/// ```
///
/// Server ticks do not have a client player.
///
/// ```compile_fail
/// use fabric::event::ServerTickEvents;
/// ServerTickEvents::END_SERVER_TICK.require_player().register(|_| Ok(()));
/// ```
///
/// A captured local reference remains scoped to the current dispatch.
///
/// ```compile_fail
/// use fabric::client::event::ClientTickEvents;
/// ClientTickEvents::END_CLIENT_TICK.require_player().register(|client| {
///     let player = client.player();
///     std::thread::spawn(move || player.id());
///     Ok(())
/// });
/// ```
#[must_use]
pub struct Tick<const ID: i32, E, P = (), const PLAYER: bool = false, const WORLD: bool = false>(
    PhantomData<fn() -> (E, P)>,
);

impl<const ID: i32, E, P, const A: bool, const B: bool> Copy for Tick<ID, E, P, A, B> {}
impl<const ID: i32, E, P, const A: bool, const B: bool> Clone for Tick<ID, E, P, A, B> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<const ID: i32, E: Source<ID>> Deref for Tick<ID, E> {
    type Target = E;
    fn deref(&self) -> &Self::Target {
        E::EVENT
    }
}

impl<const ID: i32, E, P, const A: bool, const B: bool> Tick<ID, E, P, A, B> {
    pub(super) const fn new() -> Self {
        Self(PhantomData)
    }

    pub(super) const fn event_id(self) -> i32 {
        ID
    }

    fn key(self) -> Key
    where
        P: Program,
    {
        Key {
            id: ID,
            label: Registration::<ID, P>::LABEL,
            group: Registration::<ID, P>::GROUP,
        }
    }

    /// Tick one has phase one. The default offset zero matches N, 2N, ...
    pub const fn every<const N: u32>(self) -> Tick<ID, E, Step<P, Every<N>>, A, B> {
        Tick::new()
    }
    /// Choose a phase below the period set with every().
    pub const fn offset<const N: u32>(self) -> Tick<ID, E, Step<P, Offset<N>>, A, B> {
        Tick::new()
    }
    /// Suppress the first N matches in this context.
    pub const fn skip<const N: u32>(self) -> Tick<ID, E, Step<P, Skip<N>>, A, B> {
        Tick::new()
    }
    /// Limit dispatches in this context.
    pub const fn take<const N: u32>(self) -> Tick<ID, E, Step<P, Take<N>>, A, B> {
        Tick::new()
    }
    /// Dispatch at most once in this context.
    pub const fn once(self) -> Tick<ID, E, Step<P, Take<1>>, A, B> {
        self.take()
    }
    /// Require at least N source ticks between invocations.
    pub const fn cooldown<const N: u32>(self) -> Tick<ID, E, Step<P, Cooldown<N>>, A, B> {
        Tick::new()
    }
}

impl<const ID: i32, P> Tick<ID, server::ServerEvent, P> {
    /// Check a declared static Java predicate before entering Rust. Unrelated
    /// registrations keep their own eligibility and registration order.
    ///
    /// ```
    /// use fabric::event::{ServerTickEvents, filter::ServerTickPredicate};
    /// struct Maintenance;
    /// impl ServerTickPredicate for Maintenance {
    ///     const CLASS: &'static str = "org.example.Maintenance";
    ///     const METHOD: &'static str = "due";
    /// }
    /// ServerTickEvents::END_SERVER_TICK.when_java::<Maintenance>()
    ///     .register_local(|_server| Ok(()));
    /// ```
    ///
    /// ```compile_fail
    /// use fabric::{client::event::ClientTickEvents, event::filter::ServerTickPredicate};
    /// fn invalid<T: ServerTickPredicate>() {
    ///     ClientTickEvents::END_CLIENT_TICK.when_java::<T>();
    /// }
    /// ```
    pub const fn when_java<T: filter::ServerTickPredicate>(
        self,
    ) -> Tick<ID, server::ServerEvent, Step<P, ServerGuard<T>>> {
        Tick::new()
    }
}

type ClientTick<const ID: i32, P, const A: bool, const B: bool> =
    Tick<ID, client::ClientEvent, P, A, B>;

impl<const ID: i32, P, const B: bool> ClientTick<ID, P, false, B> {
    /// Require and capture the player reference present at event entry.
    pub const fn require_player(self) -> ClientTick<ID, Step<P, RequirePlayer>, true, B> {
        Tick::new()
    }
}

impl<const ID: i32, P, const A: bool> ClientTick<ID, P, A, false> {
    /// Require and capture the client level present at event entry.
    pub const fn require_world(self) -> ClientTick<ID, Step<P, RequireWorld>, A, true> {
        Tick::new()
    }
}

impl<const ID: i32, P, const B: bool> ClientTick<ID, P, true, B> {
    /// Compare against the preceding source tick. Initial observation is silent.
    pub const fn changed<V>(self, _: Observed<V>) -> ClientTick<ID, Step<P, V>, true, B> {
        Tick::new()
    }
}

impl<const ID: i32, P, const A: bool, const B: bool> ClientTick<ID, P, A, B> {
    /// Add a generated predicate. Multiple when() clauses form a conjunction.
    pub const fn when<V: Program>(self, _: Predicate<V>) -> ClientTick<ID, Step<P, When<V>>, A, B> {
        Tick::new()
    }
    pub fn unless<V: Program>(
        self,
        value: Predicate<V>,
    ) -> ClientTick<ID, Step<P, When<filter::Negated<V>>>, A, B> {
        self.when(!value)
    }
    pub const fn singleplayer(self) -> ClientTick<ID, Step<P, When<filter::Singleplayer>>, A, B> {
        self.when(filter::Client::is_singleplayer())
    }
    pub const fn multiplayer(self) -> ClientTick<ID, Step<P, When<filter::Multiplayer>>, A, B> {
        self.when(filter::Client::is_multiplayer())
    }
    pub const fn while_focused(self) -> ClientTick<ID, Step<P, When<filter::Focused>>, A, B> {
        self.when(filter::Client::is_focused())
    }
    pub const fn in_dimension<D: Dimension>(self) -> ClientTick<ID, Step<P, When<D>>, A, B> {
        Tick::new()
    }
    /// Require N consecutive equal observations before accepting a transition.
    pub const fn debounce<const N: u32>(self) -> ClientTick<ID, Step<P, Debounce<N>>, A, B> {
        Tick::new()
    }
    /// Initial state is false. Dispatch only on a false-to-true transition.
    pub const fn on_enter(self) -> ClientTick<ID, Step<P, Enter>, A, B> {
        Tick::new()
    }
    /// Dispatch only on a true-to-false transition.
    pub const fn on_exit(self) -> ClientTick<ID, Step<P, Exit>, A, B> {
        Tick::new()
    }
    /// Dispatch on either edge of the combined predicate.
    pub const fn on_change(self) -> ClientTick<ID, Step<P, Change>, A, B> {
        Tick::new()
    }
}

/// A view over the client and the references captured with the entry predicate.
/// Replacing the active player or world cannot invalidate these local references.
#[derive(Clone, Copy)]
pub struct Captured<'event, 'frame, 'local, P, W> {
    client: &'event Minecraft<'frame, 'local>,
    player: P,
    world: W,
}

impl<'f, 'l, P, W> Deref for Captured<'_, 'f, 'l, P, W> {
    type Target = Minecraft<'f, 'l>;
    fn deref(&self) -> &Self::Target {
        self.client
    }
}
impl<'a, 'f, 'l, W> Captured<'a, 'f, 'l, &'a LocalPlayer<'f, 'l>, W> {
    pub fn player(&self) -> &'a LocalPlayer<'f, 'l> {
        self.player
    }
}
impl<'a, 'f, 'l, P> Captured<'a, 'f, 'l, P, &'a ClientLevel<'f, 'l>> {
    pub fn world(&self) -> &'a ClientLevel<'f, 'l> {
        self.world
    }
}

/// Optional Rust-only guard. This is explicit because an arbitrary closure
/// cannot be evaluated before crossing into Rust.
#[must_use]
pub struct Guarded<T, F>(T, F);

macro_rules! listeners {
    ($source:ty, $player:literal, $world:literal, $kind:ident [$($bound:ident),*],
     [$a:lifetime, $f:lifetime, $l:lifetime], $args:ident, $input:ty => $value:expr) => {
        impl<const ID: i32, P, Op> Tick<ID, $source, Step<P, Op>, $player, $world>
        where Step<P, Op>: Program {
            /// Register a synchronous listener with the ordinary scheduling policy.
            pub fn register(
                self,
                mut listener: impl for<$a, $f, $l> FnMut($input) -> Result<()> + Send + 'static,
            ) {
                self.key().register(move |$args| listener($value).map(|()| 0));
            }

            /// Always run in order on the thread that invoked the Fabric event.
            pub fn register_local(
                self,
                listener: impl for<$a, $f, $l> Fn($input) -> Result<()> + 'static $(+ $bound)*,
            ) {
                local!($kind, self.key(), move |$args| listener($value));
            }

            /// Apply a runtime check after the generated filter and before the listener.
            pub fn when_rust<F>(self, predicate: F) -> Guarded<Self, F>
            where F: for<$a, $f, $l> FnMut($input) -> Result<bool> + Send + 'static {
                Guarded(self, predicate)
            }
        }

        impl<const ID: i32, P, Op, F> Guarded<Tick<ID, $source, Step<P, Op>, $player, $world>, F>
        where Step<P, Op>: Program,
              F: for<$a, $f, $l> FnMut($input) -> Result<bool> + Send + 'static {
            pub fn register(
                self,
                mut listener: impl for<$a, $f, $l> FnMut($input) -> Result<()> + Send + 'static,
            ) {
                let Self(event, mut guard) = self;
                event.register(move |view| {
                    if guard(view)? { listener(view)?; }
                    Ok(())
                });
            }
        }
    };
}

listeners!(client::ClientEvent, false, false, client [], ['a, 'f, 'l], args,
    &'a Minecraft<'f, 'l> => object_arg!(args, 0, Minecraft));
listeners!(client::ClientEvent, true, false, client [], ['a, 'f, 'l], args,
Captured<'a,'f,'l,&'a LocalPlayer<'f,'l>,()> => Captured {
    client: object_arg!(args, 0, Minecraft),
    player: object_arg!(args, 1, LocalPlayer),
    world: (),
});
listeners!(client::ClientEvent, false, true, client [], ['a, 'f, 'l], args,
Captured<'a,'f,'l,(),&'a ClientLevel<'f,'l>> => Captured {
    client: object_arg!(args, 0, Minecraft),
    player: (),
    world: match &args.slots[1] {
        Stored::ClientLevel(world) => world,
        _ => object_arg!(args, 2, ClientLevel),
    },
});
listeners!(client::ClientEvent, true, true, client [], ['a, 'f, 'l], args,
Captured<'a,'f,'l,&'a LocalPlayer<'f,'l>,&'a ClientLevel<'f,'l>> => Captured {
    client: object_arg!(args, 0, Minecraft),
    player: object_arg!(args, 1, LocalPlayer),
    world: object_arg!(args, 2, ClientLevel),
});
listeners!(client::ClientTickEventsStartLevelTick, false, false, client [], ['a, 'f, 'l], args,
    &'a ClientLevel<'f, 'l> => object_arg!(args, 0, ClientLevel));
listeners!(server::ServerEvent, false, false, shared [Send, Sync], ['a, 'f, 'l], args,
    &'a MinecraftServer<'f, 'l> => object_arg!(args, 0, MinecraftServer));
listeners!(server::ServerTickEventsStartLevelTick, false, false, shared [Send, Sync], ['a, 'f, 'l], args,
    &'a ServerLevel<'f, 'l> => object_arg!(args, 0, ServerLevel));

/// A local delivery handler owns its work on the game thread. A readiness
/// hint never authorizes use of another queue's results or game references.
#[cfg(any(feature = "parallel", feature = "async"))]
#[must_use]
pub struct ReadyTick<const ID: i32, E> {
    signal: &'static crate::tasks::Ready,
    _source: PhantomData<fn() -> E>,
}

#[cfg(any(feature = "parallel", feature = "async"))]
impl<const ID: i32, E> Tick<ID, E> {
    /// Skip native event dispatch while no registered completion queue is ready.
    pub fn when_ready(self, signal: &'static crate::tasks::Ready) -> ReadyTick<ID, E> {
        ReadyTick {
            signal,
            _source: PhantomData,
        }
    }
}

#[cfg(any(feature = "parallel", feature = "async"))]
macro_rules! ready_listener {
    ($source:ty, $view:ident $(, $bound:ident)*) => {
        impl<const ID: i32> ReadyTick<ID, $source> {
            /// Inspect the queue on its owning game thread. Another queue
            /// sharing this signal may have woken the event.
            pub fn register_local(
                self,
                listener: impl Fn(&$view<'_, '_>) -> Result<()> + 'static $(+ $bound)*,
            ) {
                let signal = self.signal;
                signal.subscribe(ID);
                Tick::<ID, $source, Step<(), IsReady>>::new().register_local(move |view| {
                    if signal.is_ready() { listener(view)?; }
                    Ok(())
                });
            }
        }
    };
}

#[cfg(any(feature = "parallel", feature = "async"))]
ready_listener!(client::ClientEvent, Minecraft);
#[cfg(any(feature = "parallel", feature = "async"))]
ready_listener!(client::ClientTickEventsStartLevelTick, ClientLevel);
#[cfg(any(feature = "parallel", feature = "async"))]
ready_listener!(server::ServerEvent, MinecraftServer, Send, Sync);
#[cfg(any(feature = "parallel", feature = "async"))]
ready_listener!(
    server::ServerTickEventsStartLevelTick,
    ServerLevel,
    Send,
    Sync
);

#[cfg(test)]
mod tests {
    use super::{client::ClientTickEvents, filter::Player, server::ServerTickEvents};

    #[test]
    fn declared_server_test_preserves_the_exact_class_and_method() {
        struct Due;
        impl super::filter::ServerTickPredicate for Due {
            const CLASS: &'static str = "org.demo_2.Clock";
            const METHOD: &'static str = "isDue";
        }
        let event = ServerTickEvents::END_SERVER_TICK
            .every::<2>()
            .when_java::<Due>();
        assert_eq!(std::mem::size_of_val(&event), 0);
        assert!(
            event
                .key()
                .label
                .contains("every_2.guard_org/demo_2/Clock#isDue")
        );
    }

    #[test]
    fn handles_and_composed_static_builders_store_no_state() {
        let event = ClientTickEvents::END_CLIENT_TICK;
        let expression = event
            .require_player()
            .require_world()
            .when(Player::is_sneaking() & !Player::is_sprinting())
            .changed(Player::block_position())
            .every::<20>()
            .offset::<3>();
        assert_eq!(std::mem::size_of_val(&event), 0);
        assert_eq!(std::mem::size_of_val(&expression), 0);
        let server = ServerTickEvents::END_SERVER_TICK.every::<100>();
        assert_eq!(std::mem::size_of_val(&server), 0);
    }
}
