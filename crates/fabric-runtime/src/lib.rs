//! Compiler-selected entrypoints and the shared native ABI.
#![forbid(unsafe_code)]

use std::marker::PhantomData;
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};

mod segments;
mod subscriptions;
pub use jni;
pub use jni::{
    EnvUnowned,
    objects::{JClass, JObject},
};
#[doc(hidden)]
pub use segments::{Segment, with_segments};

/// Runs in both physical environments.
pub trait ModInitializer {
    fn on_initialize();
}
/// Runs on the Minecraft client.
pub trait ClientModInitializer {
    fn on_initialize_client();
}
/// Runs on a dedicated server.
pub trait DedicatedServerModInitializer {
    fn on_initialize_server();
}

/// Runs before normal mod initializers, with game classes still loading.
/// This callback must not register events or reference Minecraft classes.
pub trait PreLaunchEntrypoint {
    fn on_pre_launch();
}

pub type Entries = [Option<fn()>; 4];

/// Rust prefers a matching inherent constant over the fallback trait.
/// Queries must use the concrete mod type, not a generic type parameter.
pub struct Probe<T>(PhantomData<T>);
pub trait Missing {
    const PRE_LAUNCH: Option<fn()> = None;
    const MAIN: Option<fn()> = None;
    const CLIENT: Option<fn()> = None;
    const SERVER: Option<fn()> = None;
}
impl<T> Missing for Probe<T> {}
impl<T: PreLaunchEntrypoint> Probe<T> {
    pub const PRE_LAUNCH: Option<fn()> = Some(T::on_pre_launch);
}
impl<T: ModInitializer> Probe<T> {
    pub const MAIN: Option<fn()> = Some(T::on_initialize);
}
impl<T: ClientModInitializer> Probe<T> {
    pub const CLIENT: Option<fn()> = Some(T::on_initialize_client);
}
impl<T: DedicatedServerModInitializer> Probe<T> {
    pub const SERVER: Option<fn()> = Some(T::on_initialize_server);
}
pub const fn flags(entries: &Entries) -> u8 {
    entries[0].is_some() as u8
        | ((entries[1].is_some() as u8) << 1)
        | ((entries[2].is_some() as u8) << 2)
        | ((entries[3].is_some() as u8) << 3)
}

// A new subscription increments the revision exactly once. Java reads
// subscription words only when it observes a new revision.
static SUBSCRIPTIONS: subscriptions::Subscriptions = subscriptions::Subscriptions {
    words: [const { AtomicU32::new(0) }; 8],
    revision: AtomicI32::new(0),
};

pub fn subscribe(id: i32) {
    SUBSCRIPTIONS.insert(id);
}

pub fn subscriptions() -> i32 {
    SUBSCRIPTIONS.revision()
}

/// Prevent a panic, including a second panic from dropping its payload, from
/// escaping a native entrypoint or a detached worker. Callers remain responsible
/// for the consistency of any mutable state left by the interrupted operation.
#[doc(hidden)]
#[inline]
pub fn contain_unwind<T>(run: impl FnOnce() -> T + std::panic::UnwindSafe) -> Option<T> {
    match std::panic::catch_unwind(run) {
        Ok(value) => Some(value),
        Err(payload) => {
            discard_panic(payload);
            None
        }
    }
}

#[cold]
fn discard_panic(payload: Box<dyn std::any::Any + Send>) {
    // The payload is owned and cannot be observed again. A second arbitrary
    // destructor could repeat indefinitely. Only leak the secondary payload.
    if let Err(secondary) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(payload)))
    {
        std::mem::forget(secondary);
    }
}

/// Panama ABI. Zero checks the ABI and entrypoints. Negative selectors
/// read unsigned subscription words. Positive selectors invoke initializers.
pub fn initialize(entries: &Entries, kind: i32) -> i32 {
    if kind == 0 {
        return 0x5246_0200 | i32::from(flags(entries));
    }
    if kind < 0 {
        return SUBSCRIPTIONS.word((!kind) as usize);
    }
    let Some(entry) = (match kind {
        1 => entries[0],
        2 => entries[1],
        4 => entries[2],
        8 => entries[3],
        _ => None,
    }) else {
        return -1;
    };
    contain_unwind(entry).map_or(-2, |()| subscriptions())
}

#[cfg(test)]
mod tests {
    use super::*;
    macro_rules! check {
        ($mask:expr, $($side:ident => $func:ident),*) => {{
            struct Root;
            $(impl $side for Root { fn $func() {} })*
            const TABLE: Entries = [Probe::<Root>::MAIN, Probe::<Root>::CLIENT, Probe::<Root>::SERVER,Probe::<Root>::PRE_LAUNCH];
            assert_eq!(flags(&TABLE), $mask);
            assert_eq!(initialize(&TABLE, 0), 0x52460200 | $mask);
            for kind in [1, 2, 4, 8] {
                assert_eq!(initialize(&TABLE, kind) >= 0, $mask & kind != 0);
            }
        }}
    }

    #[test]
    fn resolves_every_combination() {
        check!(0,);
        check!(8, PreLaunchEntrypoint => on_pre_launch);
        check!(1, ModInitializer => on_initialize);
        check!(2, ClientModInitializer => on_initialize_client);
        check!(3, ModInitializer => on_initialize, ClientModInitializer => on_initialize_client);
        check!(4, DedicatedServerModInitializer => on_initialize_server);
        check!(5, ModInitializer => on_initialize, DedicatedServerModInitializer => on_initialize_server);
        check!(6, ClientModInitializer => on_initialize_client, DedicatedServerModInitializer => on_initialize_server);
        check!(7, ModInitializer => on_initialize, ClientModInitializer => on_initialize_client,
            DedicatedServerModInitializer => on_initialize_server);
    }
    #[test]
    fn revisions_cover_multiple_words_and_do_not_count_duplicates() {
        let initial = subscriptions();
        for id in [0, 31, 32, 107, 107] {
            subscribe(id);
        }
        assert_eq!(subscriptions(), initial + 4);
        let entries = [None; 4];
        assert_eq!(initialize(&entries, !0) as u32, 0x8000_0001);
        assert_eq!(initialize(&entries, !1), 1);
        assert_eq!(initialize(&entries, !3), 1 << 11);
        assert_eq!(initialize(&entries, i32::MIN), 0);
    }
    #[test]
    fn an_initializer_cannot_unwind_while_dropping_a_panic_payload() {
        static DROPS: AtomicU32 = AtomicU32::new(0);
        struct Failure;
        impl Drop for Failure {
            fn drop(&mut self) {
                DROPS.fetch_add(1, Ordering::Relaxed);
                std::panic::panic_any(Failure);
            }
        }
        let table: Entries = [
            Some(|| std::panic::panic_any(Failure)),
            Some(|| {}),
            None,
            None,
        ];
        assert_eq!(initialize(&table, 1), -2);
        assert_eq!(DROPS.load(Ordering::Relaxed), 1);
        assert!(initialize(&table, 2) >= 0);
    }
    #[test]
    fn contains_panics_and_rejects_unknown_selectors() {
        let table: Entries = [Some(|| panic!("fixture")), None, None, None];
        assert_eq!(initialize(&table, 1), -2);
        assert_eq!(initialize(&table, 3), -1);
    }
}
