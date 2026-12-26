//! Coalesce completed work across game-thread queues. The Java tick guard
//! reads a coarse count per event. Rust rechecks the exact signal before
//! invoking its listener and a queue drain takes ownership of its own results.
use crate::events::eligibility;
use std::{
    collections::BTreeSet,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
};

/// Wake a tick listener only while a queue has completed work. A signal may
/// be shared by thread-local queues for different servers. If one has work
/// another server's listener may drain an empty queue. Always use a queue
/// scoped to the destination game instance and validate each result again.
///
/// ~~~no_run
/// use fabric::{event::ServerTickEvents, tasks::{BoundedTasks, Ready}};
/// static REPLIES: Ready = Ready::new();
/// thread_local! {
///     static TASKS: BoundedTasks<String> = BoundedTasks::new(32).notify(&REPLIES);
/// }
/// ServerTickEvents::END_SERVER_TICK.when_ready(&REPLIES).register_local(|_server| {
///     for result in TASKS.with(BoundedTasks::drain_ready) {
///         println!("{result}");
///     }
///     Ok(())
/// });
/// ~~~
pub struct Ready {
    queues: AtomicUsize,
    events: Mutex<BTreeSet<i32>>,
}

impl Ready {
    /// An empty signal can be shared across registrations without allocation.
    pub const fn new() -> Self {
        Self {
            queues: AtomicUsize::new(0),
            events: Mutex::new(BTreeSet::new()),
        }
    }

    /// A drain or cancellation can consume results after this hint is read.
    pub fn is_ready(&self) -> bool {
        self.queues.load(Ordering::Acquire) != 0
    }

    pub(crate) fn subscribe(&'static self, event: i32) {
        let mut events = self.events.lock().unwrap_or_else(PoisonError::into_inner);
        if events.insert(event) && self.is_ready() {
            eligibility::signal(event, true);
        }
    }

    /// Called under the queue lock exactly once per empty/non-empty edge.
    /// Registration takes only the signal lock. No signal ever locks a queue.
    pub(super) fn change(&self, ready: bool) {
        let events = self.events.lock().unwrap_or_else(PoisonError::into_inner);
        let edge = if ready {
            self.queues.fetch_add(1, Ordering::Release) == 0
        } else {
            self.queues.fetch_sub(1, Ordering::Release) == 1
        };
        if edge {
            for &event in &*events {
                eligibility::signal(event, ready);
            }
        }
    }
}

impl Default for Ready {
    fn default() -> Self {
        Self::new()
    }
}
