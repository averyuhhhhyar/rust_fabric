//! Bounded CPU and asynchronous work with game-thread completion.
//!
//! Copy the input while the game references are valid. Submit only owned work,
//! then drain its outputs on the appropriate client or server thread. Keep a
//! separate queue per game instance and cancel it before discarding the owner.
//! Recheck player identity, permissions and world membership before applying
//! a result. A disconnect can happen while an expression is being evaluated.
use std::{
    collections::VecDeque,
    fmt,
    panic::AssertUnwindSafe,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

// A new identity makes completed work from a cancelled generation stale.
// Notify additionally wakes parked futures, without retaining task handles.
#[cfg(feature = "async")]
type Generation = tokio::sync::Notify;
#[cfg(not(feature = "async"))]
type Generation = ();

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
    generation: Arc<Generation>,
    jobs: usize,
    ready: VecDeque<T>,
    // Some(n) means that a consumer is delivering the first n results.
    // New completions append to the back without extending that batch.
    delivering: Option<usize>,
    signal: Option<&'static Ready>,
}

impl<T> State<T> {
    fn take_ready(&mut self) -> VecDeque<T> {
        if let Some(remaining) = &mut self.delivering {
            *remaining = 0;
        }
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
                generation: Arc::default(),
                jobs: 0,
                ready: VecDeque::new(),
                delivering: None,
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
        let ready = self.state().take_ready();
        Vec::from(ready).into_iter()
    }

    /// Deliver the current batch in completion order, stopping at the first
    /// error. The attempted value is consumed. All later values remain queued
    /// and count toward capacity, even if delivery panics. New completions
    /// wait for the next batch.
    ///
    /// User code runs without the queue lock. A concurrent or nested call
    /// returns immediately. Explicit cancellation or draining still takes
    /// precedence and ends the batch without delivering newer completions.
    pub fn try_for_each_ready<E>(&self, deliver: impl FnMut(T) -> Result<(), E>) -> Result<(), E> {
        {
            let mut state = self.state();
            if state.delivering.is_some() || state.ready.is_empty() {
                return Ok(());
            }
            state.delivering = Some(state.ready.len());
        }
        Batch(self).try_for_each(deliver)
    }

    /// Invalidate waiting and running jobs and drop all undelivered outputs.
    /// A running CPU job is allowed to finish but its result is discarded.
    /// Cancelled jobs retain a slot until their worker releases the input,
    /// keeping repeated cancel/submit cycles bounded too.
    pub fn cancel_all(&self) {
        let (previous, running) = {
            let mut state = self.state();
            let running = if state.jobs == 0 {
                None
            } else {
                Some(std::mem::take(&mut state.generation))
            };
            (state.take_ready(), running)
        };
        #[cfg(feature = "async")]
        if let Some(cancelled) = running {
            cancelled.notify_waiters();
        }
        #[cfg(not(feature = "async"))]
        drop(running);
        drop(previous);
    }
}

impl<T: Send + 'static> BoundedTasks<T> {
    /// Start one owned future on the mod's Tokio runtime. A full queue or
    /// unavailable runtime rejects immediately. Successful outputs share the
    /// same game-thread delivery and capacity limits as CPU work.
    ///
    /// Unfinished futures are dropped on cancellation. Their slots remain
    /// occupied until that drop completes. An in-progress poll may finish, so
    /// revalidate the target of any external side effect inside the future.
    ///
    /// ~~~compile_fail
    /// use fabric::{client::event::ClientTickEvents, tasks::BoundedTasks};
    /// let queue = BoundedTasks::new(2);
    /// ClientTickEvents::END_CLIENT_TICK.register(move |client| {
    ///     queue.try_submit_async(async move { client.player().is_ok() }).unwrap();
    ///     Ok(())
    /// });
    /// ~~~
    #[cfg(feature = "async")]
    pub fn try_submit_async(
        &self,
        future: impl Future<Output = T> + Send + 'static,
    ) -> Result<(), Full> {
        let permit = self.reserve()?;
        let runtime = crate::asynchronous::runtime().map_err(|_| Full)?;
        permit.spawn(runtime, future);
        Ok(())
    }

    #[cfg(feature = "parallel")]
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

/// A batch owns its cursor and no values. Unwinding a delivery restores
/// access to the remaining results for the next game tick.
struct Batch<'a, T>(&'a BoundedTasks<T>);

impl<T> Iterator for Batch<'_, T> {
    type Item = T;

    fn next(&mut self) -> Option<Self::Item> {
        let mut state = self.0.state();
        let remaining = state.delivering.as_mut()?;
        *remaining = remaining.checked_sub(1)?;
        let result = state.ready.pop_front()?;
        if state.ready.is_empty()
            && let Some(signal) = state.signal
        {
            signal.change(false);
        }
        Some(result)
    }
}

impl<T> Drop for Batch<'_, T> {
    fn drop(&mut self) {
        self.0.state().delivering = None;
    }
}

/// An allocation identity cannot wrap around while a cancelled worker holds
/// a copy. The worker checks it before starting and again under the same lock
/// as cancellation when publishing the result.
struct Permit<T> {
    shared: Arc<Mutex<State<T>>>,
    generation: Arc<Generation>,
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
            state.ready.push_back(value);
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

#[cfg(feature = "async")]
impl<T: Send + 'static> Permit<T> {
    fn spawn(
        self,
        runtime: &tokio::runtime::Runtime,
        future: impl Future<Output = T> + Send + 'static,
    ) {
        // The future owns the permit even if shutdown discards it before
        // its first poll. A completed but cancelled result is discarded again
        // at publication under the same lock as generation replacement.
        drop(runtime.spawn(async move {
            let value = self.until_cancelled(future).await;
            if let Some(value) = value {
                self.finish(value);
            }
        }));
    }

    fn until_cancelled(
        &self,
        future: impl Future<Output = T> + 'static,
    ) -> impl Future<Output = Option<T>> + '_ {
        use std::{future::poll_fn, pin::pin, task::Poll};

        // Subscribe before checking identity. notify_waiters reaches even an
        // unpolled Notified created before cancellation. If cancellation won
        // before subscription, the generation check catches it instead.
        let cancelled = self.generation.notified();
        let active = self.active();
        async move {
            if !active {
                return None;
            }
            let mut cancelled = pin!(cancelled);
            let mut work = pin!(future);
            poll_fn(|cx| {
                if cancelled.as_mut().poll(cx).is_ready() {
                    return Poll::Ready(None);
                }
                fabric_runtime::contain_unwind(AssertUnwindSafe(|| work.as_mut().poll(cx)))
                    .map_or(Poll::Ready(None), |outcome| outcome.map(Some))
            })
            .await
        }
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

#[cfg(all(test, feature = "async"))]
mod async_tests;
#[cfg(all(test, feature = "parallel"))]
mod tests;
