// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! A default applies on post-load, not when switching dimensions.
use super::{Actor, existing, for_actor};
use crate::regions::{SelectionMode, Selector, round::Kind};

// Same order as RegionSelectorType.values(). The extending polygon has no
// persistent enum value and must not silently become a regular polygon.
const TYPES: [(SelectionMode, &str); 7] = [
    (SelectionMode::Cuboid, "CUBOID"),
    (SelectionMode::Extend, "EXTENDING_CUBOID"),
    (SelectionMode::Round(Kind::Cylinder), "CYLINDER"),
    (SelectionMode::Round(Kind::Sphere), "SPHERE"),
    (SelectionMode::Round(Kind::Ellipsoid), "ELLIPSOID"),
    (SelectionMode::Polygon { extend: false }, "POLYGON"),
    (SelectionMode::Convex, "CONVEX_POLYHEDRON"),
];

#[derive(Default)]
pub(crate) struct Preference {
    kind: Option<usize>,
    revision: u32,
}

impl Preference {
    pub(crate) fn revision(&self) -> u32 {
        self.revision
    }

    pub(crate) fn set(&mut self, mode: SelectionMode) -> Option<&'static str> {
        let index = TYPES.iter().position(|entry| entry.0 == mode)?;
        self.write(index);
        Some(TYPES[index].1)
    }

    fn write(&mut self, index: usize) {
        self.kind = Some(index);
        // Even a second write of the same value marks the session dirty.
        self.revision = self.revision.wrapping_add(1);
    }

    fn stamp(&self) -> i64 {
        self.kind.map_or(0, |index| {
            (i64::from(self.revision) << 8) | (index as i64 + 1)
        })
    }
}

impl Actor {
    fn preference(&self) -> &Preference {
        self.current
            .as_ref()
            .and_then(|id| self.worlds.get(id))
            .map_or(&self.pending_default, |state| &state.preference)
    }

    fn apply_default(&mut self) {
        let Some(index) = self.preference().kind else {
            return;
        };
        let mode = TYPES[index].0;
        self.saved_selector = None;
        if let Some(state) = self.current_mut() {
            state.selector = Selector::empty(mode);
        } else {
            self.initial_mode = mode;
        }
    }
}

// CommandSession sends bit 8 on initial preference restoration only.
// Never replace a selector already assigned by a command or another plugin.
const RESTORE: i32 = 1 << 8;

/// Zero is a read, -1 is an explicit post-load and positive values are
/// one-based enum ordinals. Neither a read nor post-load creates a session.
#[fabric::java_export(class = "dev.rustfabric.worldedit.PlayerSelection", abi = "panama")]
fn preference(identity: &[u8], action: i32) -> i64 {
    let Ok(key) = str::from_utf8(identity) else {
        return -1;
    };
    let restore = (RESTORE + 1..=RESTORE + TYPES.len() as i32).contains(&action);
    let action = if restore { action - RESTORE } else { action };
    if key.is_empty() || !(-1..=TYPES.len() as i32).contains(&action) {
        return -1;
    }
    if action <= 0 {
        let Some(owner) = existing(key) else {
            return 0;
        };
        if action == 0 {
            return owner
                .try_borrow()
                .map_or(-2, |actor| actor.preference().stamp());
        }
        let Ok(mut actor) = owner.try_borrow_mut() else {
            return -2;
        };
        actor.apply_default();
        return actor.preference().stamp();
    }
    let owner = for_actor(key.to_owned());
    let Ok(mut actor) = owner.try_borrow_mut() else {
        return -2;
    };
    if restore {
        if actor.current.is_none() && actor.preference().kind.is_none() {
            actor.pending_default.write(action as usize - 1);
            actor.apply_default();
        }
        return actor.preference().stamp();
    }
    let preference = match actor.current_mut() {
        Some(state) => &mut state.preference,
        None => &mut actor.pending_default,
    };
    preference.write(action as usize - 1);
    preference.stamp()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{local_session, math::BlockVector3};

    #[test]
    fn restore_before_first_command_never_resets_an_existing_selection() {
        local_session::clear();
        for action in [RESTORE, RESTORE + 8, RESTORE + 255] {
            assert_eq!(preference(b"absent", action), -1);
        }
        assert!(existing("absent").is_none());
        let stamp = preference(b"a", RESTORE + 4);
        assert_eq!(stamp & 255, 4);
        assert_eq!(preference(b"a", RESTORE + 1), stamp);
        let owner = existing("a").unwrap();
        {
            let mut actor = owner.borrow_mut();
            let (session, _) = actor.in_world("world".into());
            assert_eq!(session.selector.mode(), SelectionMode::Round(Kind::Sphere));
            session
                .selector
                .update(false, crate::math::BlockVector3::ZERO);
            assert_eq!(preference(b"a", RESTORE + 2), -2);
        }
        assert_eq!(preference(b"a", RESTORE + 2), stamp);
        assert!(owner.borrow().assigned_selection().is_some());

        let active = for_actor("b".into());
        active.borrow_mut().in_world("world".into());
        assert_eq!(preference(b"b", RESTORE + 3), 0);
        assert_eq!(
            active.borrow_mut().current_mut().unwrap().selector.mode(),
            SelectionMode::Cuboid
        );
        local_session::clear();
    }

    #[test]
    fn ordinal_contract_and_dirty_rewrites() {
        let mut pref = Preference::default();
        assert_eq!(pref.stamp(), 0);
        for (i, alias) in [
            "cuboid",
            "extend",
            "cyl",
            "sphere",
            "ellipsoid",
            "poly",
            "convex",
        ]
        .iter()
        .enumerate()
        {
            let mode = SelectionMode::parse(alias).unwrap();
            assert_eq!(pref.set(mode), Some(TYPES[i].1));
            let first = pref.stamp();
            assert_eq!(first & 255, i as i64 + 1);
            assert_eq!(pref.set(mode), Some(TYPES[i].1));
            assert_ne!(pref.stamp(), first);
        }
        let previous = pref.stamp();
        assert!(pref.set(SelectionMode::Polygon { extend: true }).is_none());
        assert_eq!(pref.stamp(), previous);
    }

    #[test]
    fn default_moves_across_worlds_without_changing_live_geometry_until_post_load() {
        local_session::clear();
        let stamp = preference(b"first", 2);
        let actor = existing("first").unwrap();
        {
            let mut actor = actor.borrow_mut();
            let (state, _) = actor.in_world("old".into());
            assert_eq!(state.selector.mode(), SelectionMode::Cuboid);
            state.selector.update(false, BlockVector3::ZERO);
            let (other, _) = actor.in_world("second".into());
            assert_eq!(other.preference.stamp(), stamp);
            assert_eq!(
                other.preference.set(SelectionMode::Convex),
                Some("CONVEX_POLYHEDRON")
            );
            let (back, _) = actor.in_world("old".into());
            assert_eq!(back.selector.primary, Some(BlockVector3::ZERO));
            assert_eq!(back.preference.stamp() & 255, 7);
            actor.in_world("second".into());
            assert!(actor.assigned_selection().is_some());
        }
        let changed = preference(b"first", 0);
        assert_eq!(preference(b"first", -1), changed);
        assert!(actor.borrow().assigned_selection().is_none());
        assert_eq!(
            actor.borrow_mut().in_world("old".into()).0.selector.mode(),
            SelectionMode::Convex
        );
        local_session::clear();
        assert_eq!(preference(b"first", 0), 0);
    }

    #[test]
    fn pending_default_is_loaded_only_on_request_and_nested_mutations_fail_closed() {
        local_session::clear();
        for code in [-2, 0, -1, 8, i32::MAX] {
            assert_eq!(
                preference(b"absent", code),
                if code == 0 || code == -1 { 0 } else { -1 }
            );
            assert!(existing("absent").is_none());
        }
        assert_eq!(preference(b"", 1), -1);
        assert_eq!(preference(&[0xff], 1), -1);
        let stamp = preference(b"first", 4);
        assert_eq!(preference(b"first", -1), stamp);
        let owner = existing("first").unwrap();
        {
            let mut actor = owner.borrow_mut();
            assert_eq!(preference(b"first", 3), -2);
            assert_eq!(preference(b"first", -1), -2);
            assert_eq!(preference(b"first", 0), -2);
            assert_eq!(preference(b"second", 6) & 255, 6);
            let (state, _) = actor.in_world("world".into());
            assert_eq!(state.selector.mode(), SelectionMode::Round(Kind::Sphere));
            assert_eq!(state.preference.stamp(), stamp);
        }
        assert_eq!(preference(b"first", 0), stamp);
        assert_eq!(preference(b"first", 3) & 255, 3);
        assert_eq!(owner.borrow().preference().stamp() & 255, 3);
        local_session::clear();
    }
}
