// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! WorldEdit LocalSession and history, owned by the server thread.
use crate::{
    edit_session::ChangeSet,
    function::{BlockCatalog, Mask},
    regions::Selector,
};
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    rc::Rc,
};

#[derive(Default)]
pub(crate) struct LocalSession {
    pub selector: Selector,
    pub history: History,
    pub blocks: BlockCatalog,
    pub mask: Option<Mask>,
    pub use_primary: bool,
}

type Sessions = HashMap<(String, String), Rc<RefCell<LocalSession>>>;

thread_local! {
    // A new integrated server can reuse a Java thread. SERVER_STOPPED
    // clears actor state before another world becomes visible.
    static SESSIONS: RefCell<Sessions> = RefCell::default();
}

pub(crate) fn clear() {
    SESSIONS.with_borrow_mut(HashMap::clear);
}

/// Release the map borrow before touching Java. A same-player recursive
/// command fails try_borrow_mut without deadlocking or aliasing an edit.
pub(crate) fn for_actor(identity: String, dimension: String) -> Rc<RefCell<LocalSession>> {
    SESSIONS
        .with_borrow_mut(|sessions| Rc::clone(sessions.entry((identity, dimension)).or_default()))
}

#[derive(Default)]
pub(crate) struct History {
    pub past: VecDeque<ChangeSet>,
    pub future: Vec<ChangeSet>,
}

impl History {
    // LocalSession.MAX_HISTORY_SIZE in the reference configuration.
    const LIMIT: usize = 15;

    pub fn remember(&mut self, change: ChangeSet) {
        if change.is_empty() {
            return;
        }
        self.future.clear();
        self.past.push_back(change);
        if self.past.len() > Self::LIMIT {
            self.past.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_commands_and_server_restart_are_isolated() {
        let actor = || for_actor("a".into(), "world".into());
        let a = actor();
        let mut live = a.borrow_mut();
        live.use_primary = true;
        assert!(actor().try_borrow_mut().is_err());
        let guest = for_actor("guest".into(), "world".into());
        assert!(!guest.borrow().use_primary);
        clear();
        assert!(!actor().borrow().use_primary);
    }

    #[test]
    fn sessions_are_local_to_server_threads() {
        let actor = for_actor("a".into(), "world".into());
        actor.borrow_mut().use_primary = true;
        std::thread::spawn(|| {
            assert!(!for_actor("a".into(), "world".into()).borrow().use_primary);
        })
        .join()
        .unwrap();
        assert!(actor.borrow().use_primary);
    }
}
