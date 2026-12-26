//! Bounded CPU work with game-thread completion.
//!
//! Copy the input while the game references are valid. Submit only owned work,
//! then drain its outputs on the appropriate client or server thread. Keep a
//! separate queue per game instance and cancel it before discarding the owner.
//! Recheck player identity, permissions and world membership before applying
//! a result. A disconnect can happen while an expression is being evaluated.
use std::{
    fmt,
    panic::AssertUnwindSafe,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

mod signal;
pub use signal::Ready;

/// No submission slot is available. The caller may skip this request or
/// report backpressure immediately, without waiting on a worker.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Full;

impl fmt::Display for Full {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("no Fabric task submission slot is available")
    }
}
impl std::error::Error for Full {}

/// Capacity covers jobs waiting for a worker, running jobs and unconsumed
/// results together. No queue lock is held while running or dropping user code.
pub struct BoundedTasks<T> {
    capacity: usize,
    shared: Arc<Mutex<State<T>>>,
}

struct State<T> {
    generation: Arc<()>,
    jobs: usize,
    ready: Vec<T>,
    signal: Option<&'static Ready>,
}

impl<T> State<T> {
    fn take_ready(&mut self) -> Vec<T> {
        if !self.ready.is_empty()
            && let Some(signal) = self.signal
        {
            signal.change(false);
        }
        std::mem::take(&mut self.ready)
    }
}

impl<T> BoundedTasks<T> {
    /// A capacity of zero disables submissions without starting the pool.
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            shared: Arc::new(Mutex::new(State {
                generation: Arc::new(()),
                jobs: 0,
                ready: Vec::new(),
                signal: None,
            })),
        }
    }

    /// Associate a signal with this queue. Replacing a signal moves any
    /// already available results to the new signal without a lost wakeup.
    pub fn notify(self, signal: &'static Ready) -> Self {
        {
            let mut state = self.state();
            let old = state.signal.replace(signal);
            if !state.ready.is_empty() {
                signal.change(true);
                if let Some(previous) = old {
                    previous.change(false);
                }
            }
        }
        self
    }

    fn state(&self) -> MutexGuard<'_, State<T>> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn reserve(&self) -> Result<Permit<T>, Full> {
        let mut state = self.state();
        if state.jobs + state.ready.len() >= self.capacity {
            return Err(Full);
        }
        state.jobs += 1;
        Ok(Permit {
            shared: Arc::clone(&self.shared),
            generation: Arc::clone(&state.generation),
            reserved: true,
        })
    }

    /// Total capacity currently occupied, including results awaiting delivery.
    pub fn pending(&self) -> usize {
        let state = self.state();
        state.jobs + state.ready.len()
    }

    /// Take a snapshot in completion order. Later results wait for the next
    /// drain. The iterator owns its values and holds no lock on the queue.
    pub fn drain_ready(&self) -> std::vec::IntoIter<T> {
        self.state().take_ready().into_iter()
    }

    /// Invalidate waiting and running jobs and drop all undelivered outputs.
    /// A running CPU job is allowed to finish but its result is discarded.
    /// Cancelled jobs retain a slot until their worker releases the input,
    /// keeping repeated cancel/submit cycles bounded too.
    pub fn cancel_all(&self) {
        let previous = {
            let mut state = self.state();
            if state.jobs != 0 {
                state.generation = Arc::new(());
            }
            state.take_ready()
        };
        drop(previous);
    }
}

impl<T: Send + 'static> BoundedTasks<T> {
    /// Submit a CPU calculation to the existing Rayon pool. No worker may
    /// wait for a response from the game thread. A panic runs the panic hook
    /// and frees its slot without unwinding into Rayon's detached task handler.
    ///
    /// A live event view cannot be sent to the queue.
    ///
    /// ~~~compile_fail
    /// use fabric::{client::event::ClientTickEvents, tasks::BoundedTasks};
    /// let tasks = BoundedTasks::new(8);
    /// ClientTickEvents::END_CLIENT_TICK.register(move |client| {
    ///     tasks.try_submit_cpu(move || client.player().is_ok()).unwrap();
    ///     Ok(())
    /// });
    /// ~~~
    pub fn try_submit_cpu(&self, work: impl FnOnce() -> T + Send + 'static) -> Result<(), Full> {
        let permit = self.reserve()?;
        let pool = crate::parallel::workers().ok_or(Full)?;
        pool.spawn_fifo(move || {
            let _ = fabric_runtime::contain_unwind(AssertUnwindSafe(move || {
                if permit.active() {
                    permit.finish(work());
                }
            }));
        });
        Ok(())
    }
}

impl<T> Drop for BoundedTasks<T> {
    fn drop(&mut self) {
        self.cancel_all();
    }
}

/// An allocation identity cannot wrap around while a cancelled worker holds
/// a copy. The worker checks it before starting and again under the same lock
/// as cancellation when publishing the result.
struct Permit<T> {
    shared: Arc<Mutex<State<T>>>,
    generation: Arc<()>,
    reserved: bool,
}

impl<T> Permit<T> {
    fn active(&self) -> bool {
        let state = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::ptr_eq(&state.generation, &self.generation)
    }

    fn finish(mut self, value: T) {
        let mut state = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        if Arc::ptr_eq(&state.generation, &self.generation) {
            state.ready.push(value);
            if state.ready.len() == 1
                && let Some(signal) = state.signal
            {
                signal.change(true);
            }
        }
        state.jobs -= 1;
        self.reserved = false;
    }
}

impl<T> Drop for Permit<T> {
    fn drop(&mut self) {
        if self.reserved {
            self.shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .jobs -= 1;
        }
    }
}

#[cfg(test)]
mod tests;
