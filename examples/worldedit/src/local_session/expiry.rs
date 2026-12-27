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

struct Departure {
    left: Rc<Instant>,
    name: Option<Box<str>>,
}

// A cached command owner need not ever have acquired a Java session.
// Keep just the last visible name while this exact disconnect is pending.
pub(crate) fn player_left(id: &str, name: &str) {
    super::disconnect(id);
    if !name.is_empty() && name.len() <= 1024 && SESSIONS.with_borrow(|map| map.contains_key(id)) {
        IDLE.with_borrow_mut(|map| {
            if let Some(entry) = map.get_mut(id) {
                entry.name = Some(name.into());
            }
        });
    }
}

pub(crate) struct Lookup<'a> {
    pub id: String,
    name: &'a str,
    token: Option<Rc<Instant>>,
}

impl<'a> Lookup<'a> {
    // An empty ID asks the server for a unique connected actor. Two cached
    // names, or an active match alongside a cached one, cannot be resolved.
    pub(crate) fn find(name: &'a str) -> Option<Self> {
        IDLE.with_borrow(|map| {
            let mut hits = map
                .iter()
                .filter(|(_, entry)| entry.name.as_deref() == Some(name));
            let first = hits.next();
            if hits.next().is_some() {
                return None;
            }
            let (id, token) = match first {
                Some((id, entry)) => (id.clone(), Some(Rc::clone(&entry.left))),
                None => (String::new(), None),
            };
            Some(Self { id, name, token })
        })
    }

    pub(crate) fn cached_name(&self) -> &str {
        if self.token.is_some() { self.name } else { "" }
    }

    pub(crate) fn current(&self) -> bool {
        match &self.token {
            None => Self::find(self.name).is_some_and(|other| other.token.is_none()),
            Some(token) => Self::find(self.name)
                .and_then(|other| other.token)
                .is_some_and(|other| Rc::ptr_eq(&other, token)),
        }
    }
}

thread_local! {
    // A new token distinguishes two departures even at the same clock tick.
    static IDLE: RefCell<HashMap<String, Departure>> = RefCell::default();
}

pub(super) fn clear() {
    IDLE.with_borrow_mut(HashMap::clear);
}

pub(super) fn departed(id: &str) {
    IDLE.with_borrow_mut(|idle| {
        idle.insert(
            id.to_owned(),
            Departure {
                left: Rc::new(Instant::now()),
                name: None,
            },
        )
    });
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
            if now.saturating_duration_since(*left.left) > grace {
                due.push((id.clone(), Rc::clone(&left.left)));
            }
        }
    });
    for (id, token) in due {
        // Never borrow the actor map across a player or session lookup.
        if !available(&id)? {
            continue;
        }
        IDLE.with_borrow_mut(|idle| {
            if !idle
                .get(&id)
                .is_some_and(|left| Rc::ptr_eq(&left.left, &token))
            {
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
        let left = IDLE.with_borrow(|map| *map["first"].left);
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

    #[test]
    fn exact_names_are_scoped_to_one_retained_departure() {
        sessions::clear();
        player_left("unused", "NoSession");
        assert!(Lookup::find("NoSession").unwrap().id.is_empty());
        for id in ["first", "second"] {
            sessions::for_actor(id.into());
        }
        let start = Lookup::find("Exact Name").unwrap();
        assert!(start.current() && start.id.is_empty() && start.cached_name().is_empty());
        player_left("first", "Exact Name");
        assert!(!start.current());
        let first = Lookup::find("Exact Name").unwrap();
        assert!(first.current());
        assert_eq!(first.id, "first");
        assert_eq!(first.cached_name(), "Exact Name");
        assert!(Lookup::find("exact name").unwrap().id.is_empty());
        player_left("second", "Exact Name");
        assert!(Lookup::find("Exact Name").is_none() && !first.current());
        connected("first");
        assert_eq!(Lookup::find("Exact Name").unwrap().id, "second");
        let replaced = Lookup::find("Exact Name").unwrap();
        connected("second");
        player_left("second", "Exact Name");
        assert!(!replaced.current());
        let current = Lookup::find("Exact Name").unwrap();
        collect::<()>(
            Instant::now() + Duration::from_secs(3),
            Duration::ZERO,
            |_| Ok(true),
        )
        .unwrap();
        assert!(!current.current());
        assert!(Lookup::find("Exact Name").unwrap().id.is_empty());
        player_left("first", "Other");
        let old = Lookup::find("Other").unwrap();
        sessions::clear();
        assert!(!old.current());
    }
}
