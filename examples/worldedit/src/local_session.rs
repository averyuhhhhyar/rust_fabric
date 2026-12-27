// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! WorldEdit LocalSession and history, owned by the server thread.
mod placement;
pub use placement::{Placement, PlacementType};

use crate::{
    command::tool::Wands,
    extent::clipboard::ClipboardHolder,
    function::{BlockCatalog, Mask},
    history::History,
    regions::Selector,
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

#[derive(Default)]
pub struct LocalSession {
    pub(crate) selector: Selector,
    pub(crate) wands: Wands,
    pub(crate) last_interaction: Option<(i64, bool)>,
    pub(crate) clipboard: Option<ClipboardHolder>,
    pub(crate) history: History,
    pub(crate) blocks: BlockCatalog,
    pub(crate) distribution: Option<std::sync::Arc<[crate::command::distribution::Count]>>,
    pub(crate) mask: Option<Mask>,
    pub(crate) snapshot: Option<String>,
    pub(crate) timezone: String,
    pub(crate) change_limit: Option<i32>,
    pub(crate) timeout: Option<i32>,
    pub(crate) trace: crate::command::trace::Trace,
    pub(crate) reorder: crate::edit_session::reorder::Reorder,
    pub(crate) effects: crate::util::side_effect_set::SideEffectSet,
    placement: Placement,
}

type Sessions = HashMap<(String, String), Rc<RefCell<LocalSession>>>;

thread_local! {
    // A new integrated server can reuse a Java thread. SERVER_STOPPED
    // clears actor state before another world becomes visible.
    static SESSIONS: RefCell<Sessions> = RefCell::default();
    static OVERRIDES: RefCell<HashMap<String, Rc<str>>> = RefCell::default();
}

pub(crate) fn clear() {
    SESSIONS.with_borrow_mut(HashMap::clear);
    OVERRIDES.with_borrow_mut(HashMap::clear);
}

/// Dimension keys are resolved against the live server for each command.
/// Never retain a level object, even for a long-lived console override.
pub(crate) fn set_world(identity: String, key: Option<String>) {
    OVERRIDES.with_borrow_mut(|overrides| {
        if let Some(key) = key {
            overrides.insert(identity, Rc::from(key));
        } else {
            overrides.remove(&identity);
        }
    });
}

pub(crate) fn world(identity: &str) -> Option<Rc<str>> {
    OVERRIDES.with_borrow(|overrides| overrides.get(identity).cloned())
}

/// Suggestions may inspect a clipboard without opening a session or
/// holding its borrow across a registry lookup.
pub(crate) fn has_clipboard(identity: String, dimension: String) -> bool {
    SESSIONS.with_borrow(|sessions| {
        sessions
            .get(&(identity, dimension))
            .is_some_and(|session| session.try_borrow().is_ok_and(|s| s.clipboard.is_some()))
    })
}

/// Release the map borrow before touching Java. A same-player recursive
/// command fails try_borrow_mut without deadlocking or aliasing an edit.
pub(crate) fn for_actor(identity: String, dimension: String) -> Rc<RefCell<LocalSession>> {
    SESSIONS
        .with_borrow_mut(|sessions| Rc::clone(sessions.entry((identity, dimension)).or_default()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_commands_and_server_restart_are_isolated() {
        let actor = || for_actor("a".into(), "world".into());
        let a = actor();
        let mut live = a.borrow_mut();
        live.set_place_at_pos1(true);
        assert!(actor().try_borrow_mut().is_err());
        let guest = for_actor("guest".into(), "world".into());
        assert!(!guest.borrow().is_place_at_pos1());
        clear();
        assert!(!actor().borrow().is_place_at_pos1());
    }

    #[test]
    fn world_override_is_scoped_to_the_actor_and_cleared_on_stop() {
        clear();
        set_world(String::new(), Some("minecraft:overworld".into()));
        assert_eq!(world("").as_deref(), Some("minecraft:overworld"));
        assert!(world("player").is_none());
        set_world("player".into(), Some("example:test".into()));
        set_world(String::new(), None);
        assert!(world("").is_none());
        assert_eq!(world("player").as_deref(), Some("example:test"));
        clear();
        assert!(world("player").is_none());
    }

    #[test]
    fn sessions_are_local_to_server_threads() {
        let actor = for_actor("a".into(), "world".into());
        actor.borrow_mut().set_place_at_pos1(true);
        std::thread::spawn(|| {
            assert!(
                !for_actor("a".into(), "world".into())
                    .borrow()
                    .is_place_at_pos1()
            );
        })
        .join()
        .unwrap();
        assert!(actor.borrow().is_place_at_pos1());
    }
}
