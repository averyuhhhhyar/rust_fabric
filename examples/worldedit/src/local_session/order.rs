// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! A nested JVM edit may inspect the current mode while Rust owns the undo
//! cursor. It must never change the buffering policy midway through an edit.
use super::{Actor, SESSIONS};
use crate::{edit_session::reorder::Reorder, util::side_effect_set::SideEffectSet};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

#[derive(Default)]
pub(super) struct Policy {
    mode: Cell<Reorder>,
    effects: Cell<SideEffectSet>,
    blocks: Cell<Option<i32>>,
    timeout: Cell<Option<i32>>,
}

impl Policy {
    pub(super) fn apply_to(&self, state: &mut super::LocalSession) {
        state.reorder = self.mode.get();
        state.effects = self.effects.get();
        state.change_limit = self.blocks.get();
        state.timeout = self.timeout.get();
    }
}

pub(super) struct Entry {
    actor: Rc<RefCell<Actor>>,
    policy: Rc<Policy>,
    pending_disconnect: Cell<bool>,
}

impl Default for Entry {
    fn default() -> Self {
        let actor = Actor::default();
        Self {
            policy: Rc::clone(&actor.policy),
            pending_disconnect: Cell::new(false),
            actor: Rc::new(RefCell::new(actor)),
        }
    }
}

impl Entry {
    pub(super) fn owner(&self) -> Rc<RefCell<Actor>> {
        if self.pending_disconnect.get() {
            self.disconnect();
        }
        Rc::clone(&self.actor)
    }

    // A command may trigger a disconnect while holding its own actor. Run
    // cleanup before the next successful acquisition, never from another thread.
    pub(super) fn disconnect(&self) {
        if let Ok(mut actor) = self.actor.try_borrow_mut() {
            self.pending_disconnect.set(false);
            actor.disconnect();
        } else {
            self.pending_disconnect.set(true);
        }
    }
}

// The caller already has exclusive access to this session. Keep the current
// command snapshot and the policy for subsequent edits in sync before replying.
pub(crate) fn set_command_order(
    key: &str,
    state: &mut super::LocalSession,
    mode: Reorder,
) -> crate::Result<()> {
    SESSIONS
        .with_borrow(|all| all.get(key).map(|entry| entry.policy.mode.set(mode)))
        .ok_or_else(|| crate::Error::message("The edit session has closed."))?;
    state.reorder = mode;
    Ok(())
}

// One-based EditSession.ReorderMode ordinals. Zero reads without allocation.
// Retirement during a callback takes effect at the next actor acquisition.
#[fabric::java_export(class = "dev.rustfabric.worldedit.SessionPolicy", abi = "panama")]
fn reorder(identity: &[u8], action: i32) -> i32 {
    let Ok(key) = str::from_utf8(identity) else {
        return -1;
    };
    if key.is_empty() || action < -1 {
        return -1;
    }
    if action <= 0 {
        return SESSIONS.with_borrow(|all| {
            let Some(entry) = all.get(key) else { return 2 };
            if action == -1 {
                entry.policy.mode.set(Reorder::Fast);
                entry.policy.effects.set(SideEffectSet::defaults());
                entry.policy.blocks.set(None);
                entry.policy.timeout.set(None);
            }
            match entry.policy.mode.get() {
                Reorder::Multi => 1,
                Reorder::Fast => 2,
                Reorder::None => 3,
            }
        });
    }
    let mode = match action {
        1 => Reorder::Multi,
        2 => Reorder::Fast,
        3 => Reorder::None,
        _ => return -1,
    };
    write(key, action, |policy| policy.mode.set(mode))
}

pub(crate) fn set_command_effects(
    key: &str,
    state: &mut super::LocalSession,
    effects: SideEffectSet,
) -> crate::Result<()> {
    SESSIONS
        .with_borrow(|all| all.get(key).map(|entry| entry.policy.effects.set(effects)))
        .ok_or_else(|| crate::Error::message("The edit session has closed."))?;
    state.effects = effects;
    Ok(())
}

// -1 reads the immutable two-bit-per-effect representation. Reject invalid
// slots before allocating an actor or changing a previous setting.
#[fabric::java_export(class = "dev.rustfabric.worldedit.SessionPolicy", abi = "panama")]
fn effects(identity: &[u8], bits: i32) -> i32 {
    let Ok(key) = str::from_utf8(identity) else {
        return -1;
    };
    if key.is_empty() {
        return -1;
    }
    if bits == -1 {
        return SESSIONS.with_borrow(|all| {
            i32::from(
                all.get(key)
                    .map(|entry| entry.policy.effects.get())
                    .unwrap_or_default()
                    .bits(),
            )
        });
    }
    let Some(set) = u16::try_from(bits).ok().and_then(SideEffectSet::from_bits) else {
        return -1;
    };
    write(key, bits, |policy| policy.effects.set(set))
}

#[derive(Clone, Copy)]
pub(crate) enum SessionLimit {
    Blocks,
    Timeout,
}

impl SessionLimit {
    fn setting(self, policy: &Policy) -> &Cell<Option<i32>> {
        match self {
            Self::Blocks => &policy.blocks,
            Self::Timeout => &policy.timeout,
        }
    }

    // Called only when an explicit setting or permission clamp changes the
    // actor's limits. Subsequent block and expression evaluations read Rust data.
    pub(crate) fn store(
        self,
        source: &mut fabric::server::commands::Context,
        state: &mut super::LocalSession,
        value: i32,
    ) -> crate::Result<()> {
        self.publish(&source.player_id()?.unwrap_or_default(), state, value)
    }

    fn publish(self, key: &str, state: &mut super::LocalSession, value: i32) -> crate::Result<()> {
        SESSIONS
            .with_borrow(|all| {
                all.get(key)
                    .map(|entry| self.setting(&entry.policy).set(Some(value)))
            })
            .ok_or_else(|| crate::Error::message("The edit session has closed."))?;
        match self {
            Self::Blocks => state.change_limit = Some(value),
            Self::Timeout => state.timeout = Some(value),
        }
        Ok(())
    }
}

// Every Java int, including negative values, is a possible API setting.
// Use a wider result to report refusal without conflating it with a limit.
#[fabric::java_export(class = "dev.rustfabric.worldedit.SessionPolicy", abi = "panama")]
fn limit(identity: &[u8], timeout: bool, update: bool, value: i32) -> i64 {
    let Ok(key) = str::from_utf8(identity) else {
        return i64::MIN;
    };
    if key.is_empty() {
        return i64::MIN;
    }
    let which = if timeout {
        SessionLimit::Timeout
    } else {
        SessionLimit::Blocks
    };
    if !update {
        return SESSIONS.with_borrow(|all| {
            i64::from(
                all.get(key)
                    .and_then(|entry| which.setting(&entry.policy).get())
                    .unwrap_or(value),
            )
        });
    }
    if write(key, 0, |policy| which.setting(policy).set(Some(value))) < 0 {
        return i64::MIN;
    }
    i64::from(value)
}

fn write(key: &str, result: i32, apply: impl FnOnce(&Policy)) -> i32 {
    SESSIONS.with_borrow_mut(|all| {
        let entry = all.entry(key.to_owned()).or_default();
        let Ok(_owner) = entry.actor.try_borrow_mut() else {
            return -2;
        };
        apply(&entry.policy);
        result
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local_session::{clear, existing, for_actor};

    #[test]
    fn nested_leave_survives_busy_lookups_and_only_retires_the_old_connection() {
        use crate::local_session::disconnect;
        clear();
        disconnect("absent");
        assert!(existing("absent").is_none());
        assert_eq!(reorder(b"a", 3), 3);
        assert_eq!(effects(b"a", 0), 0);
        let owner = for_actor("a".into());
        let mut active = owner.borrow_mut();
        let epoch = active.connection_epoch;
        active.in_world("world".into());
        disconnect("a");
        assert!(existing("a").unwrap().try_borrow_mut().is_err());
        disconnect("a");
        active.current_mut().unwrap().last_interaction = Some((7, false));
        drop(active);
        let rejoined = existing("a").unwrap();
        assert!(Rc::ptr_eq(&owner, &rejoined));
        let mut session = rejoined.borrow_mut();
        assert_ne!(session.connection_epoch, epoch);
        assert_eq!(session.current_mut().unwrap().last_interaction, None);
        session.current_mut().unwrap().last_interaction = Some((9, true));
        drop(session);
        let next = for_actor("a".into());
        assert_eq!(
            next.borrow_mut().current_mut().unwrap().last_interaction,
            Some((9, true))
        );
        assert_eq!(effects(b"a", -1), 0);
        assert_eq!(reorder(b"a", 0), 3);
        clear();
    }

    #[test]
    fn effects_follow_reorder_lifetime_and_preserve_hidden_and_delayed_bits() {
        use crate::util::side_effect_set::{SideEffect, State};
        clear();
        let all = SideEffectSet::defaults();
        let defaults = i32::from(all.bits());
        let custom = all
            .with(SideEffect::Network, State::Off)
            .with(SideEffect::Lighting, State::Delayed);
        let bits = i32::from(custom.bits());
        assert_eq!(effects(b"a", -1), defaults);
        for invalid in [-2, 3, 0x10000] {
            assert_eq!(effects(b"a", invalid), -1);
        }
        assert!(existing("a").is_none());
        assert_eq!(effects(b"a", bits), bits);
        let owner = existing("a").unwrap();
        let mut actor = owner.borrow_mut();
        let session = actor.in_world("one".into()).0;
        assert_eq!(session.effects, custom);
        assert_eq!(effects(b"a", 0), -2);
        assert_eq!(effects(b"a", -1), bits);
        set_command_effects("a", session, SideEffectSet::none()).unwrap();
        assert_eq!(effects(b"a", -1), 0x5000);
        assert_eq!(effects(b"b", -1), defaults);
        let second = actor.in_world("two".into()).0;
        assert_eq!(second.effects, SideEffectSet::none());
        assert_eq!(reorder(b"a", -1), 2);
        assert_eq!(second.effects, SideEffectSet::none());
        assert_eq!(effects(b"a", -1), defaults);
        assert_eq!(actor.current_mut().unwrap().effects, all);
        clear();
    }

    #[test]
    fn command_caps_follow_the_actor_and_retirement_reveals_configured_defaults() {
        clear();
        assert_eq!(limit(b"a", true, false, 87), 87);
        assert_eq!(limit(b"", true, true, 0), i64::MIN);
        assert!(existing("a").is_none());
        assert_eq!(limit(b"a", false, true, i32::MIN), i64::from(i32::MIN));
        assert_eq!(limit(b"a", true, true, 45), 45);
        let actor = existing("a").unwrap();
        let mut owner = actor.borrow_mut();
        let one = owner.in_world("one".into()).0;
        assert_eq!(one.change_limit, Some(i32::MIN));
        assert_eq!(one.timeout, Some(45));
        SessionLimit::Blocks.publish("a", one, 13).unwrap();
        SessionLimit::Timeout.publish("a", one, 0).unwrap();
        assert_eq!(limit(b"a", false, false, -1), 13);
        assert_eq!(limit(b"a", true, false, 87), 0);
        assert_eq!(limit(b"b", false, false, -1), -1);
        assert_eq!(limit(b"a", false, true, -1), i64::MIN);
        let two = owner.in_world("two".into()).0;
        assert_eq!((two.change_limit, two.timeout), (Some(13), Some(0)));
        assert_eq!(reorder(b"a", -1), 2);
        assert_eq!((two.change_limit, two.timeout), (Some(13), Some(0)));
        assert_eq!(limit(b"a", false, false, -1), -1);
        assert_eq!(limit(b"a", true, false, 100), 100);
        let one = owner.in_world("one".into()).0;
        assert_eq!((one.change_limit, one.timeout), (None, None));
        clear();
    }

    #[test]
    fn mode_tracks_actor_and_is_readable_inside_history_callbacks() {
        clear();
        assert_eq!(reorder(b"a", 0), 2);
        assert_eq!(reorder(b"a", 4), -1);
        assert_eq!(reorder(&[255], 1), -1);
        assert!(existing("a").is_none());
        assert_eq!(reorder(b"a", 1), 1);
        let owner = for_actor("a".into());
        {
            let mut actor = owner.borrow_mut();
            let first = actor.in_world("one".into()).0;
            assert_eq!(first.reorder, Reorder::Multi);
            set_command_order("a", first, Reorder::None).unwrap();
            assert_eq!(reorder(b"a", 0), 3);
            assert_eq!(reorder(b"a", 1), -2);
            assert_eq!(reorder(b"b", 0), 2);
            let second = actor.in_world("two".into()).0;
            assert_eq!(second.reorder, Reorder::None);
            assert_eq!(reorder(b"a", -1), 2);
            assert_eq!(second.reorder, Reorder::None);
        }
        assert_eq!(
            existing("a")
                .unwrap()
                .borrow_mut()
                .current_mut()
                .unwrap()
                .reorder,
            Reorder::Fast
        );
        assert_eq!(reorder(b"a", 3), 3);
        assert_eq!(
            owner.borrow_mut().in_world("one".into()).0.reorder,
            Reorder::None
        );
        clear();
        assert_eq!(reorder(b"a", 0), 2);
    }
}
