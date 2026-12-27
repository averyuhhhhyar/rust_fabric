//! A play disconnect can arrive on a network thread. Only a numeric identity,
//! cancellation flags and weak references to Send + Sync schedulers cross
//! threads. Client callbacks and live Minecraft objects stay on their owner.
use std::{
    cell::RefCell,
    collections::BTreeMap,
    rc::Rc,
    sync::{
        Arc, Mutex, PoisonError, Weak,
        atomic::{AtomicBool, Ordering},
    },
};

type Stops = Rc<Vec<Rc<dyn Fn()>>>;
type Cancel = dyn Fn(i64) + Send + Sync;

thread_local! {
    static STOP: RefCell<Stops> = RefCell::default();
    static CANCEL: RefCell<Vec<Arc<Cancel>>> = const { RefCell::new(Vec::new()) };
    static LAST: RefCell<Option<Arc<Session>>> = const { RefCell::new(None) };
    static CURRENT: RefCell<Option<Arc<Session>>> = const { RefCell::new(None) };
}

pub(crate) struct Session {
    pub id: i64,
    closed: AtomicBool,
}
impl Session {
    pub(crate) fn active(&self) -> bool {
        !self.closed.load(Ordering::Acquire)
    }
}

struct Registry {
    // One high-water mark per reusable weak Java client slot. The generation
    // prevents a late positive dispatch from reviving a closed connection.
    slots: BTreeMap<u32, Arc<Session>>,
    listeners: Vec<Weak<Cancel>>,
}

impl Registry {
    const fn new() -> Self {
        Self {
            slots: BTreeMap::new(),
            listeners: Vec::new(),
        }
    }

    fn add(&mut self, handler: &Arc<Cancel>) {
        self.listeners.retain(|weak| weak.strong_count() != 0);
        self.listeners.push(Arc::downgrade(handler));
    }

    fn observe(registry: &Mutex<Self>, token: i64) -> Option<Arc<Session>> {
        let id = token.checked_abs()?;
        let slot = id as u32;
        if id >> 32 == 0 || slot > i32::MAX as u32 {
            return None;
        }
        let mut registry = registry.lock().unwrap_or_else(PoisonError::into_inner);
        let mut retire = None;
        if let Some(current) = registry.slots.get(&slot) {
            if id < current.id {
                return None;
            }
            if id == current.id && token > 0 {
                return current.active().then(|| Arc::clone(current));
            }
            if !current.closed.swap(true, Ordering::AcqRel) {
                retire = Some(current.id);
            }
            if id == current.id && retire.is_none() {
                return None;
            }
        }
        let next = Arc::new(Session {
            id,
            closed: AtomicBool::new(token < 0),
        });
        registry.slots.insert(slot, Arc::clone(&next));
        if let Some(retired) = retire {
            let handlers = registry
                .listeners
                .iter()
                .filter_map(Weak::upgrade)
                .collect::<Vec<_>>();
            drop(registry);
            // Neither the registry lock nor a thread-local borrow is held
            // while notifying workers or dropping their pending inputs.
            for cancel in handlers {
                cancel(retired);
            }
        }
        (token > 0).then_some(next)
    }
}

static REGISTRY: Mutex<Registry> = Mutex::new(Registry::new());

pub(super) fn subscribe(handler: impl Fn(i64) + Send + Sync + 'static) {
    let handler: Arc<Cancel> = Arc::new(handler);
    REGISTRY
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .add(&handler);
    let first = CANCEL.with_borrow_mut(|listeners| {
        listeners.push(handler);
        listeners.len() == 1
    });
    if first {
        // The session.join dependency already requests a token-only adapter.
        // Tracking the regular JOIN key here would also retain PacketSender.
        fabric_runtime::subscribe(super::CLIENT_JOIN_ID);
        for key in [
            super::client::ClientPlayConnectionEvents::DISCONNECT.0,
            super::client::ClientLifecycleEvents::CLIENT_STOPPING.0,
        ] {
            key.track();
            fabric_runtime::subscribe(key.id);
        }
    }
}
// Default subscriptions have no session token and live until client stop.
// Run cleanup before any stop observer can throw or panic.
pub(super) fn on_stop(handler: impl Fn() + 'static) {
    let first = STOP.with_borrow_mut(|listeners| {
        let first = listeners.is_empty();
        Rc::make_mut(listeners).push(Rc::new(handler));
        first
    });
    if first {
        let key = super::client::ClientLifecycleEvents::CLIENT_STOPPING.0;
        key.track();
        fabric_runtime::subscribe(key.id);
    }
}

#[inline]
pub(super) fn stop(event: i32) {
    const ENABLED: bool = super::client::ClientLifecycleEvents::CLIENT_STOPPING
        .0
        .label
        .is_empty();
    if ENABLED && event == super::CLIENT_STOPPING_ID {
        let listeners = STOP.with_borrow(Rc::clone);
        for cancel in listeners.iter() {
            cancel();
        }
    }
}

pub(super) struct Guard(Option<Arc<Session>>);
impl Guard {
    pub(super) fn enter(token: i64) -> Self {
        // The common same-connection path takes no registry lock. Closing a
        // session publishes to all these thread-local handles at once.
        let current = if token <= 0 {
            Registry::observe(&REGISTRY, token)
        } else if let Some(cached) =
            LAST.with_borrow(|last| last.as_ref().filter(|session| session.id == token).cloned())
        {
            cached.active().then_some(cached)
        } else {
            let next = Registry::observe(&REGISTRY, token);
            LAST.set(next.clone());
            next
        };
        Self(CURRENT.replace(current))
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        CURRENT.set(self.0.take());
    }
}

pub(super) fn active() -> Option<Arc<Session>> {
    CURRENT.with_borrow(|current| current.as_ref().filter(|s| s.active()).cloned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn token(generation: i64, slot: u32) -> i64 {
        generation << 32 | slot as i64
    }

    #[test]
    fn off_thread_retirement_suppresses_suspended_and_late_positive_frames() {
        let a = token(1, 1);
        let b = token(2, 2);
        let next = token(3, 1);
        let outer = Guard::enter(a);
        let old = active().unwrap();
        let nested = Guard::enter(b);
        std::thread::spawn(move || drop(Guard::enter(-a)))
            .join()
            .unwrap();
        assert!(!old.active());
        assert_eq!(active().unwrap().id, b);
        drop(nested);
        assert!(active().is_none());
        {
            let _late = Guard::enter(a);
            assert!(active().is_none());
        }
        {
            let _new = Guard::enter(next);
            std::thread::spawn(move || drop(Guard::enter(-a)))
                .join()
                .unwrap();
            assert_eq!(active().unwrap().id, next);
        }
        assert!(active().is_none());
        drop(outer);
    }

    #[test]
    fn clients_on_separate_game_threads_keep_independent_epochs() {
        let joined = std::sync::Barrier::new(3);
        let closed = std::sync::Barrier::new(3);
        std::thread::scope(|scope| {
            for slot in [101, 102] {
                let joined = &joined;
                let closed = &closed;
                scope.spawn(move || {
                    let id = token(4, slot);
                    let _outer = Guard::enter(id);
                    joined.wait();
                    closed.wait();
                    assert_eq!(active().is_some(), slot == 102);
                    let _repeat = Guard::enter(id);
                    assert_eq!(active().is_some(), slot == 102);
                });
            }
            joined.wait();
            drop(Guard::enter(-token(4, 101)));
            closed.wait();
        });
    }

    #[test]
    fn retirement_before_first_dispatch_cannot_be_undone_by_old_tokens() {
        let registry = Mutex::new(Registry::new());
        for invalid in [0, i64::MIN, 1, -1, token(1, u32::MAX)] {
            assert!(Registry::observe(&registry, invalid).is_none());
        }
        for i in 1..=2048 {
            let id = token(i, 7);
            assert!(Registry::observe(&registry, -id).is_none());
            assert!(Registry::observe(&registry, id).is_none());
            assert!(Registry::observe(&registry, -id).is_none());
        }
        assert_eq!(registry.lock().unwrap().slots.len(), 1);
    }

    #[test]
    fn cancellation_runs_outside_the_registry_lock_and_releases_weak_subscriptions() {
        let registry = Arc::new(Mutex::new(Registry::new()));
        let notified = Arc::new(Mutex::new(Vec::new()));
        let handler: Arc<Cancel> = {
            let registry = Arc::clone(&registry);
            let notified = Arc::clone(&notified);
            Arc::new(move |id| {
                assert!(registry.try_lock().is_ok());
                notified.lock().unwrap().push(id);
            })
        };
        registry.lock().unwrap().add(&handler);
        let first = Registry::observe(&registry, token(1, 5)).unwrap();
        let second = Registry::observe(&registry, token(2, 5)).unwrap();
        assert!(!first.active() && second.active());
        assert!(Registry::observe(&registry, -first.id).is_none());
        assert!(Registry::observe(&registry, -second.id).is_none());
        assert_eq!(*notified.lock().unwrap(), vec![first.id, second.id]);
        drop(handler);
        let next: Arc<Cancel> = Arc::new(|_| {});
        registry.lock().unwrap().add(&next);
        assert_eq!(registry.lock().unwrap().listeners.len(), 1);
    }

    #[test]
    fn closing_a_session_stops_polling_all_its_inputs_before_each_listener_is_notified() {
        use crate::{
            asynchronous::subscription::{Policy, Subscription, Waiting},
            events::eligibility::Busy,
        };
        use std::{sync::atomic::AtomicI32, time::Duration};
        use tokio::{runtime::Builder, sync::oneshot};

        static WORD: AtomicI32 = AtomicI32::new(0);
        let registry = Mutex::new(Registry::new());
        let old = Registry::observe(&registry, token(1, 1)).unwrap();
        let other = Registry::observe(&registry, token(2, 2)).unwrap();
        let runtime = Builder::new_current_thread().enable_time().build().unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&seen);
        let progress = Arc::new(tokio::sync::Notify::new());
        let signal = Arc::clone(&progress);
        let handle = runtime.handle().clone();
        let wait = move || {
            runtime.block_on(async {
                tokio::time::timeout(Duration::from_secs(5), progress.notified())
                    .await
                    .unwrap();
            });
        };
        let tasks = Subscription::new(
            handle,
            move |(number, release): (i32, Option<oneshot::Receiver<()>>)| {
                let log = Arc::clone(&log);
                let signal = Arc::clone(&signal);
                async move {
                    log.lock().unwrap().push(number);
                    if number != 2 {
                        signal.notify_one();
                    }
                    if let Some(wait) = release {
                        wait.await.unwrap();
                        log.lock().unwrap().push(-number);
                    }
                }
            },
            Busy::test_lane(&WORD),
            Policy {
                concurrency: 1,
                waiting: Waiting::Queue(2),
                timeout: None,
            },
        );
        let (tx, rx) = oneshot::channel();
        tasks.submit_scoped(Arc::clone(&old), (1, Some(rx)));
        wait();
        assert_eq!(*seen.lock().unwrap(), [1]);
        tasks.submit_scoped(old, (2, None));
        tasks.submit_scoped(other, (3, None));
        assert_eq!(WORD.load(Ordering::Acquire), 1);

        // Drive the worker between closing the session and notifying this
        // listener. Neither resuming 1 nor starting 2 is valid in this gap.
        let release = Mutex::new(Some(tx));
        let earlier: Arc<Cancel> = Arc::new(move |_| {
            release.lock().unwrap().take().unwrap().send(()).unwrap();
            wait();
        });
        let later: Arc<Cancel> = Arc::new(move |id| tasks.cancel_for(id));
        registry.lock().unwrap().add(&earlier);
        registry.lock().unwrap().add(&later);
        Registry::observe(&registry, -token(1, 1));
        assert_eq!(*seen.lock().unwrap(), [1, 3]);
        assert_eq!(WORD.load(Ordering::Acquire), 0);
    }
}
