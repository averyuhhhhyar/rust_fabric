// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! WorldEdit LocalSession and history, owned by the server thread.
pub(crate) mod expiry;
mod order;
pub(crate) use order::{
    EffectOrigin, SessionLimit, clipboard as exchange, mask, set_command_effects,
    set_command_order, set_command_placement, set_command_tracing, set_watchdog, snapshot, zone,
};
mod placement;
mod preference;
mod selection;
pub use placement::{Placement, PlacementType};

use crate::{
    command::tool::Wands,
    edit_session::reorder::Reorder,
    extent::clipboard::ClipboardHolder,
    function::{BlockCatalog, Mask},
    history::History,
    regions::{SelectionMode, Selector},
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

#[derive(Default)]
pub struct LocalSession {
    pub(crate) selector: Selector,
    pub(crate) preference: preference::Preference,
    pub(crate) cui: crate::command::cui::Link,
    pub(crate) last_interaction: Option<(i64, bool)>,
    pub(crate) clipboard: Option<ClipboardHolder>,
    pub(crate) history: History,
    pub(crate) blocks: BlockCatalog,
    pub(crate) distribution: Option<std::sync::Arc<[crate::command::distribution::Count]>>,
    pub(crate) mask: Option<Mask>,
    pub(crate) change_limit: Option<i32>,
    pub(crate) timeout: Option<i32>,
    pub(crate) watchdog_disabled: bool,
    pub(crate) trace: crate::command::trace::Trace,
    pub(crate) reorder: Reorder,
    pub(crate) effects: crate::util::side_effect_set::SideEffectSet,
    placement: Placement,
}

/// Tools, clipboard and the history cursor follow the actor. Each recorded edit
/// resolves its original level separately. Click coalescing stays local.
#[derive(Default)]
pub(crate) struct Actor {
    worlds: HashMap<String, LocalSession>,
    wands: Wands,
    policy: Rc<order::Policy>,
    current: Option<String>,
    // The JVM may set a preference before the first dimension is entered.
    pending_default: preference::Preference,
    initial_mode: SelectionMode,
    saved_selector: Option<(String, Selector)>,
    pub(crate) connection_epoch: u64,
}

impl Actor {
    pub(crate) fn tool_bindings(&mut self) -> &mut Wands {
        &mut self.wands
    }

    /// Clear only per-connection state. Tool bindings, selection, user
    /// preferences and undo history belong to the actor across reconnects.
    pub(crate) fn disconnect(&mut self) {
        self.connection_epoch = self.connection_epoch.wrapping_add(1);
        for state in self.worlds.values_mut() {
            state.last_interaction = None;
            state.cui = crate::command::cui::Link::default();
        }
    }

    // The callback may already have recorded a nested hit or changed dimensions.
    pub(crate) fn finish_input(
        &mut self,
        epoch: u64,
        world: &str,
        previous: Option<(i64, bool)>,
        result: (i64, bool),
    ) {
        if self.connection_epoch == epoch
            && let Some(state) = self.worlds.get_mut(world)
            && state.last_interaction == previous
        {
            state.last_interaction = Some(result);
        }
    }

    // A moderator can replay history without changing the player's
    // dimension, selection, draw state, or current tool bindings.
    pub(crate) fn current_mut(&mut self) -> Option<&mut LocalSession> {
        let state = self.worlds.get_mut(self.current.as_ref()?)?;
        self.policy.apply_to(state);
        Some(state)
    }

    pub(crate) fn in_world(&mut self, dimension: String) -> (&mut LocalSession, &mut Wands) {
        if self.current.as_ref() == Some(&dimension) {
            let state = self.worlds.entry(dimension).or_default();
            self.policy.apply_to(state);
            return (state, &mut self.wands);
        }
        // LocalSession.getRegionSelector changes selection worlds only
        // when the user starts choosing a region there. An unrelated
        // command in another world must not discard the last selection.
        let mut selector = Selector::empty(self.initial_mode);
        let mut preference = std::mem::take(&mut self.pending_default);
        let mut history = History::default();
        let mut clipboard = None;
        let mut mask = None;
        let mut cui = crate::command::cui::Link::default();
        if let Some(last) = self.current.replace(dimension.clone())
            && let Some(previous) = self.worlds.get_mut(&last)
        {
            preference = std::mem::take(&mut previous.preference);
            history = std::mem::take(&mut previous.history);
            clipboard = previous.clipboard.take();
            mask = previous.mask.take();
            cui = std::mem::take(&mut previous.cui);
            let old = std::mem::take(&mut previous.selector);
            selector = old.unassigned();
            if old.assigned {
                self.saved_selector = Some((last, old));
            }
        }
        if let Some((_, saved)) = self.saved_selector.take_if(|(id, _)| id == &dimension) {
            selector = saved;
        }
        let state = self.worlds.entry(dimension).or_default();
        state.mask = mask;
        state.clipboard = clipboard;
        self.policy.apply_to(state);
        state.selector = selector;
        state.preference = preference;
        state.history = history;
        state.cui = cui;
        (state, &mut self.wands)
    }
}

type Sessions = HashMap<String, order::Entry>;

thread_local! {
    // A new integrated server can reuse a Java thread. SERVER_STOPPED
    // clears actor state before another world becomes visible.
    static SESSIONS: RefCell<Sessions> = RefCell::default();
    static OVERRIDES: RefCell<HashMap<String, Rc<str>>> = RefCell::default();
}

pub(crate) fn clear() {
    expiry::clear();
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
fn read_clipboard<R>(identity: &str, read: impl FnOnce(&ClipboardHolder) -> R) -> Option<R> {
    let owner = existing(identity)?;
    let actor = owner.try_borrow().ok()?;
    let current = actor
        .current
        .as_ref()
        .and_then(|name| actor.worlds.get(name))
        .and_then(|state| state.clipboard.as_ref());
    actor.policy.clipboard.read(current, read)
}

pub(crate) fn has_clipboard(identity: &str) -> bool {
    read_clipboard(identity, |_| ()).is_some()
}

pub(crate) fn clipboard(identity: &str) -> Option<ClipboardHolder> {
    read_clipboard(identity, Clone::clone)
}

pub(crate) fn disconnect(identity: &str) {
    let tracked = SESSIONS.with_borrow(|sessions| {
        if let Some(entry) = sessions.get(identity) {
            entry.disconnect();
            true
        } else {
            false
        }
    });
    if tracked || OVERRIDES.with_borrow(|worlds| worlds.contains_key(identity)) {
        expiry::departed(identity);
    }
}

pub(crate) fn existing(identity: &str) -> Option<Rc<RefCell<Actor>>> {
    SESSIONS.with_borrow(|sessions| sessions.get(identity).map(order::Entry::owner))
}

pub(crate) fn defer_history_removal(identity: &str, owner: i64) {
    SESSIONS.with_borrow(|all| {
        if let Some(entry) = all.get(identity) {
            entry.retired.borrow_mut().insert(owner);
        }
    });
}

/// Release the map borrow before touching Java. A same-player recursive
/// command fails try_borrow_mut without deadlocking or aliasing an edit.
pub(crate) fn for_actor(identity: String) -> Rc<RefCell<Actor>> {
    SESSIONS.with_borrow_mut(|sessions| sessions.entry(identity).or_default().owner())
}

#[cfg(test)]
mod tests {
    #[test]
    fn external_click_keeps_the_nested_winner_and_original_world() {
        let mut actor = super::Actor::default();
        actor.in_world("one".into()).0.last_interaction = Some((9, false));
        actor.in_world("two".into());
        actor.finish_input(actor.connection_epoch, "one", None, (9, true));
        assert_eq!(actor.worlds["one"].last_interaction, Some((9, false)));
        actor.finish_input(actor.connection_epoch, "one", Some((9, false)), (10, true));
        assert_eq!(actor.worlds["one"].last_interaction, Some((10, true)));
        assert_eq!(actor.worlds["two"].last_interaction, None);
    }

    use super::*;

    #[test]
    fn a_late_callback_cannot_reinstall_click_state_after_reconnect() {
        let mut actor = Actor::default();
        let epoch = actor.connection_epoch;
        let (state, _) = actor.in_world("one".into());
        state
            .selector
            .update(false, crate::math::BlockVector3::ZERO);
        state.last_interaction = Some((9, false));
        let (state, _) = actor.in_world("two".into());
        state.preference.last_script = Some("saved".into());
        state.preference.draw_selection = true;
        actor.disconnect();
        actor.finish_input(epoch, "two", None, (9, true));
        assert!(
            actor
                .worlds
                .values()
                .all(|state| state.last_interaction.is_none())
        );
        assert!(actor.current_mut().unwrap().preference.draw_selection);
        let (state, _) = actor.in_world("one".into());
        assert_eq!(state.preference.last_script.as_deref(), Some("saved"));
        assert_eq!(
            state.selector.primary,
            Some(crate::math::BlockVector3::ZERO)
        );
        actor.finish_input(actor.connection_epoch, "one", None, (9, true));
        assert_eq!(actor.worlds["one"].last_interaction, Some((9, true)));
    }

    #[test]
    fn clipboard_moves_with_its_owner_and_clears_across_worlds() {
        use crate::{
            extent::clipboard::BlockArrayClipboard, math::BlockVector3, regions::CuboidRegion,
        };
        use fabric::server::blocks::StateId;
        use std::sync::Arc;
        clear();
        assert!(!has_clipboard("absent"));
        assert!(existing("absent").is_none());
        let actor = for_actor("one".into());
        let origin = BlockVector3::ZERO;
        let data = BlockArrayClipboard {
            selection: CuboidRegion::new(origin, origin).into(),
            origin,
            states: vec![StateId::from_raw(0).unwrap()],
            entities: Default::default(),
            biomes: None,
            occupants: Vec::new(),
            stored: Vec::new(),
        };
        let holder: ClipboardHolder = data.into();
        let original = Arc::clone(&holder.data);
        actor.borrow_mut().in_world("a".into()).0.clipboard = Some(holder);
        assert!(has_clipboard("one"));
        assert!(!has_clipboard("two"));
        let view = clipboard("one").unwrap();
        assert!(clipboard("two").is_none());
        {
            let mut owner = actor.borrow_mut();
            let (other, _) = owner.in_world("b".into());
            assert!(Arc::ptr_eq(
                &other.clipboard.as_ref().unwrap().data,
                &original
            ));
            assert!(!has_clipboard("one"));
            assert!(clipboard("one").is_none());
            assert!(std::sync::Arc::ptr_eq(
                &view.data,
                &other.clipboard.as_ref().unwrap().data
            ));
            assert!(owner.worlds["a"].clipboard.is_none());
        }
        assert!(has_clipboard("one"));
        actor.borrow_mut().in_world("c".into()).0.clipboard = None;
        assert!(!has_clipboard("one"));
        assert!(
            actor
                .borrow_mut()
                .in_world("a".into())
                .0
                .clipboard
                .is_none()
        );
        drop(view);
        assert_eq!(Arc::strong_count(&original), 1);
        clear();
    }

    #[test]
    fn named_lookup_never_creates_a_session_or_crosses_server_stop() {
        clear();
        assert!(existing("old").is_none());
        let first = for_actor("old".to_owned());
        let mut active = first.borrow_mut();
        active
            .in_world("first".to_owned())
            .0
            .set_place_at_pos1(true);
        assert!(existing("old").unwrap().try_borrow_mut().is_err());
        drop(active);
        let reconnected = existing("old").unwrap();
        assert!(
            reconnected
                .borrow_mut()
                .current_mut()
                .unwrap()
                .is_place_at_pos1()
        );
        assert!(existing("new").is_none());
        assert!(
            for_actor("new".to_owned())
                .borrow_mut()
                .current_mut()
                .is_none()
        );
        clear();
        assert!(existing("old").is_none());
        assert!(existing("new").is_none());
    }

    fn at_pos1(id: &str, world: &str) -> bool {
        for_actor(id.into())
            .borrow_mut()
            .in_world(world.into())
            .0
            .is_place_at_pos1()
    }

    #[test]
    fn nested_commands_and_server_restart_are_isolated() {
        let actor = for_actor("a".into());
        let mut live = actor.borrow_mut();
        live.in_world("world".into()).0.set_place_at_pos1(true);
        assert!(for_actor("a".into()).try_borrow_mut().is_err());
        assert!(!at_pos1("guest", "world"));
        assert!(!has_clipboard("a"));
        drop(live);
        assert!(!at_pos1("a", "nether"));
        assert!(at_pos1("a", "world"));
        clear();
        assert!(!at_pos1("a", "world"));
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
    fn only_starting_a_new_selection_discards_the_previous_world() {
        let mut actor = Actor::default();
        let p = crate::math::BlockVector3::ZERO;
        actor.in_world("a".into()).0.selector.set(false, p).unwrap();
        assert!(actor.in_world("b".into()).0.selector.primary.is_none());
        assert_eq!(actor.in_world("a".into()).0.selector.primary, Some(p));
        actor.in_world("b".into()).0.selector.set(true, p).unwrap();
        assert!(actor.in_world("a".into()).0.selector.primary.is_none());
        assert_eq!(actor.in_world("b".into()).0.selector.secondary, Some(p));
        actor.in_world("a".into()).0.selector.clear();
        assert!(actor.in_world("b".into()).0.selector.secondary.is_none());
    }

    #[test]
    fn sessions_are_local_to_server_threads() {
        let actor = for_actor("a".into());
        actor
            .borrow_mut()
            .in_world("world".into())
            .0
            .set_place_at_pos1(true);
        std::thread::spawn(|| assert!(!at_pos1("a", "world")))
            .join()
            .unwrap();
        assert!(at_pos1("a", "world"));
    }
}
