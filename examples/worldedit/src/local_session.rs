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
    pub(crate) mask: Option<Mask>,
    placement: Placement,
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
