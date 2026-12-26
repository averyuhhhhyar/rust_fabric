//! Same-event parallel callbacks. Enable `fabric/parallel` to use Rayon.
//!
//! Register independent Rust work directly. Multiple callbacks finish within
//! the same event. Calls into Java always stay on the game thread.
//!
//! ```
//! use fabric::client::event::ClientTickEvents;
//! # fn update_index() {}
//! # fn compute_visibility() {}
//! ClientTickEvents::END_CLIENT_TICK.register(|_| { update_index(); Ok(()) });
//! ClientTickEvents::END_CLIENT_TICK.register(|_| { compute_visibility(); Ok(()) });
//! ```
//!
//! To read the game, capture one owned snapshot and share it between callbacks.
//! Use `parallel_collect` to apply results back on this same tick, in order.
//!
//! ```
//! use fabric::client::event::ClientTickEvents;
//! let analysis = ClientTickEvents::END_CLIENT_TICK.parallel_collect(
//!     |client| {
//!         let Some(player) = client.player()? else { return Ok(None) };
//!         let counts = player.inventory()?.iter()?
//!             .map(|stack| stack?.count()).collect::<fabric::Result<Vec<_>>>()?;
//!         Ok(Some(counts))
//!     },
//!     |_client, results| {
//!         if let [total, largest] = results {
//!             assert!(largest <= total);
//!         }
//!         Ok(())
//!     },
//! );
//! analysis.register(|counts| counts.iter().sum::<i32>());
//! analysis.register(|counts| counts.iter().copied().max().unwrap_or(0));
//! ```
//!
//! Java views are confined to the game thread.
//!
//! ```compile_fail
//! use fabric::client::event::ClientTickEvents;
//! let _ = ClientTickEvents::END_CLIENT_TICK.parallel(|client| client.player());
//! ```
use crate::events::List;
#[cfg(test)]
mod tests;
use fabric_runtime::jni::errors::Result;
use rayon::{ThreadPool, ThreadPoolBuilder, prelude::*};
use std::{
    sync::{Arc, OnceLock, PoisonError, RwLock},
    thread,
};

/// One lazily created, bounded pool per mod. If a host denies thread creation,
/// all work still runs before the event returns.
pub(crate) fn workers() -> Option<&'static ThreadPool> {
    static POOL: OnceLock<Option<ThreadPool>> = OnceLock::new();
    // A game getter may synchronously fire another Fabric event. All workers
    // in this pool may be waiting for the outer getter, including when the
    // nested event uses a snapshot group.
    if fabric_bindings::threaded::serving() {
        return None;
    }
    POOL.get_or_init(|| {
        let available = thread::available_parallelism().map_or(1, usize::from);
        ThreadPoolBuilder::new()
            .num_threads(available.min(4))
            .thread_name(|i| format!("rust-fabric-{i}"))
            .build()
            .inspect_err(|error| eprintln!("Using sequential Fabric callbacks: {error}"))
            .ok()
    })
    .as_ref()
}

type Callback<S, O> = Arc<dyn Fn(&S) -> O + Send + Sync>;

/// A group of independent Rust callbacks sharing one event snapshot.
///
/// The group occupies one position in the local event order and stays
/// registered after the last external handle is dropped. Worker side effects
/// are unordered. Never wait for game-thread work in a worker callback.
pub struct ParallelListeners<S, O = ()> {
    handlers: RwLock<List<Callback<S, O>>>,
}

impl<S: Send + Sync + 'static, O: Send + 'static> ParallelListeners<S, O> {
    /// Add a listener without registering another Java adapter. Changes made
    /// during dispatch take effect on the next invocation of this group.
    pub fn register(&self, listener: impl Fn(&S) -> O + Send + Sync + 'static) {
        self.handlers
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::new(listener));
    }

    pub(crate) fn new() -> Self {
        Self {
            handlers: RwLock::new(List::Empty),
        }
    }
    pub(crate) fn dispatch(
        &self,
        snapshot: impl FnOnce() -> Result<Option<S>>,
        apply: impl FnOnce(&[O]) -> Result<()>,
    ) -> Result<()> {
        let handlers = self
            .handlers
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        match handlers {
            List::Empty => Ok(()),
            List::One(only) => {
                let Some(input) = snapshot()? else {
                    return Ok(());
                };
                apply(&[only(&input)])
            }
            List::Many(handlers) => {
                let Some(input) = snapshot()? else {
                    return Ok(());
                };
                // Indexed parallel collection preserves registration order.
                let outputs: Vec<O> = match workers() {
                    Some(pool) => pool.install(|| handlers.par_iter().map(|f| f(&input)).collect()),
                    None => handlers.iter().map(|f| f(&input)).collect(),
                };
                apply(&outputs)
            }
        }
    }
}
