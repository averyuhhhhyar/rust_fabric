// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Native-only actors may never acquire a JVM session. Keep their clipboard
//! and undo history for the same grace period after the last disconnect.
use super::{OVERRIDES, SESSIONS};
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};

thread_local! {
    // A new token distinguishes two departures even at the same clock tick.
    static IDLE: RefCell<HashMap<String, Rc<Instant>>> = RefCell::default();
}

pub(super) fn clear() {
    IDLE.with_borrow_mut(HashMap::clear);
}

pub(super) fn departed(id: &str) {
    IDLE.with_borrow_mut(|idle| idle.insert(id.to_owned(), Rc::new(Instant::now())));
}

pub(crate) fn connected(id: &str) {
    IDLE.with_borrow_mut(|idle| idle.remove(id));
}

/// A negative signal means the cache refreshed without a maintenance pass.
pub(crate) fn sweep<E>(
    grace_ms: i32,
    available: impl FnMut(&str) -> Result<bool, E>,
) -> Result<(), E> {
    if let Ok(ms) = u64::try_from(grace_ms) {
        collect(Instant::now(), Duration::from_millis(ms), available)?;
    }
    Ok(())
}

fn collect<E>(
    now: Instant,
    grace: Duration,
    mut available: impl FnMut(&str) -> Result<bool, E>,
) -> Result<(), E> {
    let mut due = Vec::new();
    IDLE.with_borrow(|idle| {
        for (id, left) in idle {
            if now.saturating_duration_since(**left) > grace {
                due.push((id.clone(), Rc::clone(left)));
            }
        }
    });
    for (id, token) in due {
        // Never borrow the actor map across a player or session lookup.
        if !available(&id)? {
            continue;
        }
        IDLE.with_borrow_mut(|idle| {
            if !idle.get(&id).is_some_and(|left| Rc::ptr_eq(left, &token)) {
                return;
            }
            SESSIONS.with_borrow_mut(|actors| {
                // A nested tick can interrupt a command with an open edit.
                if actors.get(&id).is_some_and(super::order::Entry::in_use) {
                    return;
                }
                actors.remove(&id);
                OVERRIDES.with_borrow_mut(|worlds| worlds.remove(&id));
                idle.remove(&id);
            });
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local_session as sessions;

    #[test]
    fn only_confirmed_idle_actors_expire_after_grace() {
        sessions::clear();
        sessions::disconnect("unused");
        assert!(IDLE.with_borrow(HashMap::is_empty));
        let actor = sessions::for_actor("first".into());
        let weak = Rc::downgrade(&actor);
        sessions::set_world("first".into(), Some("other".into()));
        sessions::for_actor("second".into());
        sessions::disconnect("first");
        let left = IDLE.with_borrow(|map| *map["first"]);
        let grace = Duration::from_secs(60);
        sweep::<()>(-1, |_| panic!("cache-only refresh")).unwrap();
        collect::<()>(left + grace, grace, |_| panic!("at deadline")).unwrap();
        let now = left + grace + Duration::from_millis(1);
        collect::<()>(now, grace, |_| Ok(true)).unwrap();
        drop(actor);
        collect::<()>(now, grace, |_| Ok(false)).unwrap();
        assert!(collect(now, grace, |_| Err("retry")).is_err());
        assert!(weak.upgrade().is_some());
        assert!(sessions::world("first").is_some());
        collect::<()>(now, grace, |_| Ok(true)).unwrap();
        assert!(weak.upgrade().is_none());
        assert!(sessions::world("first").is_none());
        assert!(sessions::existing("second").is_some());
        sessions::clear();
    }

    #[test]
    fn reconnect_or_replacement_during_confirmation_cancels_the_old_deadline() {
        sessions::clear();
        sessions::set_world("only".into(), Some("other".into()));
        sessions::disconnect("only");
        connected("only");
        let now = Instant::now() + Duration::from_secs(60);
        collect::<()>(now, Duration::ZERO, |_| panic!("reconnected")).unwrap();
        sessions::disconnect("only");
        collect::<()>(now, Duration::ZERO, |id| {
            connected(id);
            sessions::disconnect(id);
            Ok(true)
        })
        .unwrap();
        assert!(sessions::world("only").is_some());
        collect::<()>(now, Duration::ZERO, |_| Ok(true)).unwrap();
        assert!(sessions::world("only").is_none());
        sessions::for_actor("new".into());
        sessions::disconnect("new");
        sessions::clear();
        assert!(IDLE.with_borrow(HashMap::is_empty));
    }
}
