//! An async tick listener owns a bounded set of inputs. A running worker
//! hands its permit directly to the next waiting input. No per-tick task is
//! submitted when the listener is busy, and no lock spans user code.
use crate::{
    asynchronous,
    events::{eligibility::Busy, session::Session},
};
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::{runtime::Handle, sync::Notify};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Waiting {
    Skip,
    Queue(usize),
    Latest,
}

#[derive(Clone, Copy)]
pub(crate) struct Policy {
    pub concurrency: usize,
    pub waiting: Waiting,
    pub timeout: Option<Duration>,
}

pub(crate) struct Subscription<I, F> {
    runtime: Handle,
    work: F,
    busy: Busy,
    policy: Policy,
    state: Mutex<State<I>>,
}

// One generation is shared by the active and waiting inputs of a
// connection. Unscoped registrations use owner zero. The generation remains
// valid until all cooperatively cancelled polls have released their permits.
struct Generation {
    owner: i64,
    session: Option<Arc<Session>>,
    cancelled: AtomicBool,
    changed: Notify,
}

struct Input<I> {
    generation: Arc<Generation>,
    value: I,
}

struct State<I> {
    generations: Vec<Arc<Generation>>,
    running: usize,
    waiting: VecDeque<Input<I>>,
    published: bool,
    stopped: bool,
}

impl<I> State<I> {
    fn generation(&mut self, owner: i64, session: Option<Arc<Session>>) -> Arc<Generation> {
        if let Some(active) = self.generations.iter().find(|g| g.owner == owner) {
            return Arc::clone(active);
        }
        // Only live inputs require an old owner. Keep the most recent one
        // to avoid allocating a notification for every isolated callback.
        self.generations.retain(|g| Arc::strong_count(g) > 1);
        let generation = Arc::new(Generation {
            owner,
            session,
            cancelled: AtomicBool::new(false),
            changed: Notify::new(),
        });
        self.generations.push(Arc::clone(&generation));
        generation
    }
}

impl<I, F> Subscription<I, F> {
    pub(crate) fn new(runtime: Handle, work: F, busy: Busy, policy: Policy) -> Arc<Self> {
        debug_assert!(policy.concurrency > 0);
        Arc::new(Self {
            runtime,
            work,
            busy,
            policy,
            state: Mutex::new(State {
                generations: Vec::new(),
                running: 0,
                waiting: VecDeque::new(),
                published: false,
                stopped: false,
            }),
        })
    }

    fn lock(&self) -> MutexGuard<'_, State<I>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn full(&self, state: &State<I>) -> bool {
        state.running >= self.policy.concurrency
            && match self.policy.waiting {
                Waiting::Skip => true,
                Waiting::Queue(limit) => state.waiting.len() >= limit,
                Waiting::Latest => false,
            }
    }

    // Never publish outside the lock. An earlier completion must not clear
    // a bit set by another worker's simultaneous admission.
    fn publish(&self, state: &mut State<I>) {
        let full = self.full(state);
        if state.published != full {
            self.busy.set(full);
            state.published = full;
        }
    }

    // Unscoped listeners live for the client lifetime. A suspended outer
    // tick can resume after a nested CLIENT_STOPPING callback has returned.
    pub(crate) fn stop(&self) {
        self.cancel_for(0);
    }

    pub(crate) fn cancel_for(&self, owner: i64) {
        let (old, waiting) = {
            let mut state = self.lock();
            if owner == 0 {
                state.stopped = true;
            }
            let Some(index) = state.generations.iter().position(|g| g.owner == owner) else {
                return;
            };
            let old = state.generations.swap_remove(index);
            old.cancelled.store(true, Ordering::Release);
            let mut waiting = std::mem::take(&mut state.waiting);
            if !state.generations.is_empty() {
                (waiting, state.waiting) = waiting
                    .into_iter()
                    .partition(|input| input.generation.owner == owner);
            }
            self.publish(&mut state);
            (old, waiting)
        };
        old.changed.notify_waiters();
        drop(waiting);
    }
}

impl<I, F, Fut> Subscription<I, F>
where
    I: Send + 'static,
    F: Fn(I) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    pub(crate) fn submit(self: &Arc<Self>, input: I) {
        self.submit_inner(0, input, None);
    }

    #[cfg(test)]
    fn submit_for(self: &Arc<Self>, owner: i64, value: I) {
        self.submit_inner(owner, value, None);
    }

    pub(crate) fn submit_scoped(self: &Arc<Self>, session: Arc<Session>, value: I) {
        self.submit_inner(session.id, value, Some(session));
    }

    fn submit_inner(self: &Arc<Self>, owner: i64, value: I, session: Option<Arc<Session>>) {
        let input = {
            let mut state = self.lock();
            // A concurrent disconnect marks the session closed before it
            // takes this lock. It either cancels this input or we reject it.
            if state.stopped || self.full(&state) || session.as_ref().is_some_and(|s| !s.active()) {
                return;
            }
            let input = Input {
                generation: state.generation(owner, session),
                value,
            };
            if state.running == self.policy.concurrency {
                let old = if matches!(self.policy.waiting, Waiting::Latest) {
                    state.waiting.pop_front()
                } else {
                    None
                };
                state.waiting.push_back(input);
                self.publish(&mut state);
                drop(state);
                drop(old);
                return;
            }
            state.running += 1;
            self.publish(&mut state);
            input
        };
        let mut worker = Worker {
            owner: Arc::clone(self),
            reserved: true,
        };
        drop(self.runtime.spawn(async move {
            let mut current = Some(input);
            let mut budget = 64_u8;
            while let Some(Input { generation, value }) = current.take() {
                let owner = Arc::clone(&worker.owner);
                let timeout = owner.policy.timeout;
                let task = async move { (owner.work)(value).await };
                let guarded = asynchronous::until_cancelled(
                    &generation.changed,
                    || !generation.cancelled.load(Ordering::Acquire),
                    // Closing a session precedes notifying its subscriptions.
                    // A worker may wake or take a queued input in that gap.
                    || generation.session.as_ref().is_none_or(|s| s.active()),
                    task,
                );
                if let Some(limit) = timeout {
                    let _ = tokio::time::timeout(limit, guarded).await;
                } else {
                    let _ = guarded.await;
                }
                drop(generation);
                current = worker.next();
                // Ready futures need not yield to Tokio. Limit each burst so
                // a hot FIFO cannot monopolize an executor thread.
                budget -= 1;
                if current.is_some() && budget == 0 {
                    tokio::task::yield_now().await;
                    budget = 64;
                }
            }
        }));
    }
}

// A dropped spawn, runtime shutdown or failed poll must release its slot
// even if the worker has never started.
struct Worker<I, F> {
    owner: Arc<Subscription<I, F>>,
    reserved: bool,
}

impl<I, F> Worker<I, F> {
    fn next(&mut self) -> Option<Input<I>> {
        let mut state = self.owner.lock();
        let next = match state.waiting.pop_front() {
            Some(value) => Some(value),
            None => {
                state.running -= 1;
                self.reserved = false;
                None
            }
        };
        self.owner.publish(&mut state);
        next
    }
}

impl<I, F> Drop for Worker<I, F> {
    fn drop(&mut self) {
        if !self.reserved {
            return;
        }
        let mut state = self.owner.lock();
        state.running -= 1;
        let abandoned = if state.running == 0 {
            std::mem::take(&mut state.waiting)
        } else {
            VecDeque::new()
        };
        self.owner.publish(&mut state);
        drop(state);
        drop(abandoned);
    }
}

#[cfg(test)]
mod tests;
