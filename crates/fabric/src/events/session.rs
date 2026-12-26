//! Java snapshots contain no live client handle on async workers. A scoped
//! subscription carries a per-connection integer instead. Nested disconnects
//! invalidate only active frames of that owner. A callback registered in the
//! meantime belongs to the next Java selection, as with every other event.
use std::{cell::RefCell, rc::Rc};

struct State {
    current: i64,
    parents: Vec<i64>,
}

type Stops = Rc<Vec<Rc<dyn Fn()>>>;
type Cancellations = Rc<Vec<Rc<dyn Fn(i64)>>>;

thread_local! {
    static STOP: RefCell<Stops> = RefCell::default();
    static CANCEL: RefCell<Cancellations> = RefCell::default();
    static STATE: RefCell<State> = const { RefCell::new(State { current: 0, parents:Vec::new() }) };
}

// Lifecycle cleanup runs before user observers. Even a failed callback
// cannot prevent cancellation. Subscribe each source only once per mod.
pub(super) fn subscribe(handler: impl Fn(i64) + 'static) {
    let first = CANCEL.with_borrow_mut(|listeners| {
        let first = listeners.is_empty();
        Rc::make_mut(listeners).push(Rc::new(handler));
        first
    });
    if first {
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
    const STOPPING: super::Key = super::client::ClientLifecycleEvents::CLIENT_STOPPING.0;
    if STOPPING.label.is_empty() && event == STOPPING.id {
        let listeners = STOP.with_borrow(Rc::clone);
        for cancel in listeners.iter() {
            cancel();
        }
    }
}

// ID zero means the Java adapter detected a retired session, or the event is
// not scoped. Positive IDs deliver data. Negative IDs cancel that session.
pub(super) struct Guard {
    restore: bool,
}
impl Guard {
    pub(super) fn enter(token: i64) -> Self {
        let restore = STATE.with_borrow_mut(|state| {
            if let Some(retired) = token.checked_neg().filter(|id| *id > 0) {
                for entry in &mut state.parents {
                    if *entry == retired {
                        *entry = 0;
                    }
                }
                if state.current == retired {
                    state.current = 0;
                }
            }
            let parent = std::mem::replace(&mut state.current, token);
            if parent != 0 {
                state.parents.push(parent);
            }
            parent != 0
        });
        let guard = Self { restore };
        if let Some(owner) = retiring() {
            let listeners = CANCEL.with_borrow(Rc::clone);
            for cancel in listeners.iter() {
                cancel(owner);
            }
        }
        guard
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        STATE.with_borrow_mut(|state| {
            state.current = if self.restore {
                state.parents.pop().expect("balanced event frames")
            } else {
                0
            };
        });
    }
}

pub(super) fn active() -> Option<i64> {
    let token = STATE.with_borrow(|state| state.current);
    (token > 0).then_some(token)
}

pub(super) fn retiring() -> Option<i64> {
    let token = STATE.with_borrow(|state| state.current);
    token.checked_neg().filter(|id| *id > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_closure_invalidates_only_matching_owner_frames() {
        let first = Guard::enter(11);
        let other = Guard::enter(13);
        let nested = Guard::enter(11);
        assert_eq!(active(), Some(11));
        {
            let _closing = Guard::enter(-11);
            assert_eq!(active(), None);
            assert_eq!(retiring(), Some(11));
            let _reconnected = Guard::enter(19);
            assert_eq!(active(), Some(19));
            assert_eq!(retiring(), None);
        }
        assert_eq!(active(), None);
        drop(nested);
        assert_eq!(active(), Some(13));
        drop(other);
        assert_eq!(active(), None);
        drop(first);
        assert_eq!(active(), None);
    }

    #[test]
    fn stale_getters_and_panics_restore_the_enclosing_owner() {
        let _first = Guard::enter(7);
        let result = std::panic::catch_unwind(|| {
            let _stale = Guard::enter(0);
            assert_eq!(active(), None);
            assert_eq!(retiring(), None);
            panic!("nested observer");
        });
        assert!(result.is_err());
        assert_eq!(active(), Some(7));
    }
}
