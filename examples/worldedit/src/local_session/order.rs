// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! A nested JVM edit may inspect the current mode while Rust owns the undo
//! cursor. It must never change the buffering policy midway through an edit.
pub(crate) mod clipboard;
pub(crate) mod mask;
pub(crate) mod snapshot;
pub(crate) mod zone;

use super::{Actor, Placement, PlacementType, SESSIONS};
use crate::{edit_session::reorder::Reorder, util::side_effect_set::SideEffectSet};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
    rc::Rc,
};

#[derive(Default)]
pub(super) struct Policy {
    mode: Cell<Reorder>,
    zone: RefCell<String>,
    snapshot: RefCell<snapshot::Selection>,
    mask: mask::Scope,
    pub(super) clipboard: clipboard::Scope,
    effects: Cell<SideEffectSet>,
    pending_effects: Cell<Option<EffectOrigin>>,
    blocks: Cell<Option<i32>>,
    timeout: Cell<Option<i32>>,
    tracing: Cell<bool>,
    watchdog_disabled: Cell<bool>,
    // Before explicit publication preserve the dimension-local fallback
    // used by a non-locatable command source.
    placement: Cell<Option<Placement>>,
}

impl Policy {
    pub(super) fn apply_to(&self, state: &mut super::LocalSession) {
        self.mask.sync(&mut state.mask);
        self.clipboard.sync(&mut state.clipboard);
        state.reorder = self.mode.get();
        state.effects = self.effects.get();
        state.change_limit = self.blocks.get();
        state.timeout = self.timeout.get();
        state.trace.set_active(self.tracing.get());
        state.watchdog_disabled = self.watchdog_disabled.get();
        if let Some(anchor) = self.placement.get() {
            state.set_placement(anchor);
        }
    }
}

pub(super) struct Entry {
    actor: Rc<RefCell<Actor>>,
    policy: Rc<Policy>,
    pending_disconnect: Cell<bool>,
    pub(super) retired: RefCell<BTreeSet<i64>>,
}

impl Default for Entry {
    fn default() -> Self {
        let actor = Actor::default();
        Self {
            policy: Rc::clone(&actor.policy),
            pending_disconnect: Cell::new(false),
            retired: RefCell::default(),
            actor: Rc::new(RefCell::new(actor)),
        }
    }
}

impl Entry {
    pub(super) fn in_use(&self) -> bool {
        Rc::strong_count(&self.actor) != 1
    }

    pub(super) fn owner(&self) -> Rc<RefCell<Actor>> {
        if self.pending_disconnect.get() {
            self.disconnect();
        }
        // A nested replay may have detached multiple JVM owners. Wait
        // until the active row has settled on one side of the cursor.
        let pending = !self.retired.borrow().is_empty();
        if pending && let Ok(mut actor) = self.actor.try_borrow_mut() {
            let owners = self.retired.take();
            if let Some(state) = actor.current_mut() {
                for id in owners {
                    state.history.remove_owner(id);
                }
            }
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
                entry.policy.zone.borrow_mut().clear();
                *entry.policy.snapshot.borrow_mut() = snapshot::Selection::default();
                entry.policy.mask.retire();
                entry.policy.clipboard.retire();
                entry.policy.effects.set(SideEffectSet::defaults());
                entry.policy.pending_effects.set(None);
                entry.policy.blocks.set(None);
                entry.policy.timeout.set(None);
                entry.policy.tracing.set(false);
                entry.policy.watchdog_disabled.set(false);
                entry.policy.placement.set(Some(Placement::default()));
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

// CommandSession is the sole JVM owner of the immutable view. Deliver
// replacement once even when two different objects carry the same bits.
// The low 16 bits still hold only side-effect settings.
#[derive(Clone, Copy)]
pub(crate) enum EffectOrigin {
    Preset = 1 << 16,
    Derived = 2 << 16,
}

pub(crate) fn set_command_effects(
    key: &str,
    state: &mut super::LocalSession,
    effects: SideEffectSet,
    origin: EffectOrigin,
) -> crate::Result<()> {
    SESSIONS
        .with_borrow(|all| {
            all.get(key).map(|entry| {
                entry.policy.effects.set(effects);
                entry.policy.pending_effects.set(Some(origin));
            })
        })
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
            let Some(entry) = all.get(key) else {
                return i32::from(SideEffectSet::defaults().bits());
            };
            let origin = entry
                .policy
                .pending_effects
                .take()
                .map_or(0, |source| source as i32);
            i32::from(entry.policy.effects.get().bits()) | origin
        });
    }
    let Some(set) = u16::try_from(bits).ok().and_then(SideEffectSet::from_bits) else {
        return -1;
    };
    write(key, bits, |policy| {
        policy.effects.set(set);
        policy.pending_effects.set(None);
    })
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

pub(crate) fn set_command_placement(
    key: &str,
    state: &mut super::LocalSession,
    value: Placement,
) -> crate::Result<()> {
    SESSIONS
        .with_borrow(|all| {
            all.get(key)
                .map(|entry| entry.policy.placement.set(Some(value)))
        })
        .ok_or_else(|| crate::Error::message("The edit session has closed."))?;
    state.set_placement(value);
    Ok(())
}

// PlacementType ordinals including the reserved HERE slot. HERE is resolved
// to WORLD and a fixed offset by the command parser, never stored verbatim.
const ANCHORS: [PlacementType; 6] = [
    PlacementType::World,
    PlacementType::Player,
    PlacementType::Here,
    PlacementType::Pos1,
    PlacementType::Min,
    PlacementType::Max,
];

#[fabric::java_export(class = "dev.rustfabric.worldedit.SessionPolicy", abi = "panama")]
fn anchor(identity: &[u8], offset: &mut [i32]) -> i32 {
    let Ok(key) = str::from_utf8(identity) else {
        return -1;
    };
    if key.is_empty() || offset.len() != 3 {
        return -1;
    }
    let value = SESSIONS.with_borrow(|all| {
        all.get(key)
            .and_then(|entry| entry.policy.placement.get())
            .unwrap_or_default()
    });
    offset.copy_from_slice(&[value.offset.x, value.offset.y, value.offset.z]);
    ANCHORS
        .iter()
        .position(|kind| *kind == value.kind)
        .map_or(-1, |index| index as i32)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.SessionPolicy", abi = "panama")]
fn place(identity: &[u8], index: i32, x: i32, y: i32, z: i32) -> i32 {
    let (Ok(key), Some(&kind)) = (str::from_utf8(identity), ANCHORS.get(index as usize)) else {
        return -1;
    };
    if key.is_empty() || kind == PlacementType::Here {
        return -1;
    }
    let offset = crate::math::BlockVector3::new(x, y, z);
    write(key, index, |policy| {
        policy.placement.set(Some(Placement { kind, offset }))
    })
}

// Tracing belongs to the actor. Failed locations belong to one operation and
// are never copied to another dimension or exposed to a nested edit.
pub(crate) fn set_command_tracing(
    key: &str,
    state: &mut super::LocalSession,
    active: bool,
) -> crate::Result<()> {
    SESSIONS
        .with_borrow(|all| all.get(key).map(|entry| entry.policy.tracing.set(active)))
        .ok_or_else(|| crate::Error::message("The edit session has closed."))?;
    state.trace.set_active(active);
    Ok(())
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.SessionPolicy", abi = "panama")]
fn tracing(identity: &[u8], action: i32) -> i32 {
    let Ok(key) = str::from_utf8(identity) else {
        return -1;
    };
    if key.is_empty() {
        return -1;
    }
    match action {
        -1 => SESSIONS.with_borrow(|all| {
            i32::from(all.get(key).is_some_and(|entry| entry.policy.tracing.get()))
        }),
        0 | 1 => write(key, action, |policy| policy.tracing.set(action == 1)),
        _ => -1,
    }
}

// LocalSession defaults to active. Keep this transient policy with the
// actor, independent of the current dimension and trace action.
pub(crate) fn set_watchdog(
    key: &str,
    state: &mut super::LocalSession,
    active: bool,
) -> crate::Result<()> {
    SESSIONS
        .with_borrow(|all| {
            all.get(key)
                .map(|entry| entry.policy.watchdog_disabled.set(!active))
        })
        .ok_or_else(|| crate::Error::message("The edit session has closed."))?;
    state.watchdog_disabled = !active;
    Ok(())
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.SessionPolicy", abi = "panama")]
fn watchdog(identity: &[u8], action: i32) -> i32 {
    let Ok(key) = str::from_utf8(identity) else {
        return -1;
    };
    if key.is_empty() {
        return -1;
    }
    match action {
        -1 => SESSIONS.with_borrow(|all| {
            i32::from(
                !all.get(key)
                    .is_some_and(|entry| entry.policy.watchdog_disabled.get()),
            )
        }),
        0 | 1 => write(key, action, |policy| {
            policy.watchdog_disabled.set(action == 0)
        }),
        _ => -1,
    }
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
    fn watchdog_is_active_by_default_and_tracks_only_this_actor() {
        clear();
        assert_eq!(watchdog(b"a", -1), 1);
        assert_eq!(watchdog(b"", 0), -1);
        assert_eq!(watchdog(b"a", 2), -1);
        assert_eq!(watchdog(&[0xff], 1), -1);
        assert!(existing("a").is_none());
        assert_eq!(watchdog(b"a", 0), 0);
        let owner = existing("a").unwrap();
        {
            let mut actor = owner.borrow_mut();
            let state = actor.in_world("one".into()).0;
            assert!(state.watchdog_disabled);
            assert_eq!(watchdog(b"a", 1), -2);
            assert_eq!(watchdog(b"a", -1), 0);
            set_watchdog("a", state, true).unwrap();
            assert!(!actor.in_world("two".into()).0.watchdog_disabled);
            assert_eq!(watchdog(b"a", -1), 1);
        }
        assert_eq!(watchdog(b"a", 0), 0);
        assert_eq!(watchdog(b"b", -1), 1);
        super::super::disconnect("a");
        assert_eq!(watchdog(b"a", -1), 0);
        assert_eq!(reorder(b"a", -1), 2);
        assert_eq!(watchdog(b"a", -1), 1);
        clear();
    }

    #[test]
    fn tracing_follows_the_actor_but_never_toggles_a_busy_operation() {
        clear();
        assert_eq!(tracing(b"a", -1), 0);
        assert_eq!(tracing(b"a", 2), -1);
        assert_eq!(tracing(&[0xff], 1), -1);
        assert_eq!(tracing(b"", 1), -1);
        assert!(existing("a").is_none());
        assert_eq!(tracing(b"a", 1), 1);
        let owner = existing("a").unwrap();
        {
            let mut actor = owner.borrow_mut();
            let state = actor.in_world("one".into()).0;
            assert!(state.trace.active());
            assert_eq!(tracing(b"a", 0), -2);
            assert_eq!(tracing(b"a", -1), 1);
            set_command_tracing("a", state, false).unwrap();
            assert!(!state.trace.active());
            assert_eq!(tracing(b"a", -1), 0);
            let state = actor.in_world("two".into()).0;
            assert!(!state.trace.active());
            set_command_tracing("a", state, true).unwrap();
            assert!(actor.in_world("one".into()).0.trace.active());
        }
        assert_eq!(tracing(b"b", -1), 0);
        super::super::disconnect("a");
        assert_eq!(tracing(b"a", -1), 1);
        assert_eq!(reorder(b"a", -1), 2);
        assert!(!owner.borrow_mut().current_mut().unwrap().trace.active());
        clear();
    }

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
        set_command_effects("a", session, SideEffectSet::none(), EffectOrigin::Derived).unwrap();
        assert_eq!(effects(b"a", -1), 0x25000);
        assert_eq!(effects(b"a", -1), 0x5000);
        set_command_effects("a", session, SideEffectSet::none(), EffectOrigin::Preset).unwrap();
        assert_eq!(effects(b"a", -1), 0x15000);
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
    fn placement_crosses_dimensions_without_re_resolving_here_or_truncating_offsets() {
        use crate::math::BlockVector3 as Point;
        clear();
        let mut out = [9; 3];
        assert_eq!(anchor(b"a", &mut out[..2]), -1);
        assert_eq!(out, [9; 3]);
        assert_eq!(anchor(b"a", &mut out), 1);
        assert_eq!(out, [0; 3]);
        for index in [-1, 2, 6] {
            assert_eq!(place(b"a", index, 0, 0, 0), -1);
        }
        assert!(existing("a").is_none());
        for index in [0, 1, 3, 4, 5] {
            assert_eq!(place(b"a", index, i32::MIN, 1, i32::MAX), index);
            assert_eq!(anchor(b"a", &mut out), index);
            assert_eq!(out, [i32::MIN, 1, i32::MAX]);
        }
        let actor = existing("a").unwrap();
        let mut owner = actor.borrow_mut();
        let state = owner.in_world("one".into()).0;
        assert_eq!(state.placement().kind, PlacementType::Max);
        let here = Placement {
            kind: PlacementType::Here,
            offset: Point::EAST,
        }
        .resolve(Some(Point::new(i32::MAX, 3, -1)))
        .unwrap();
        set_command_placement("a", state, here).unwrap();
        assert_eq!(place(b"a", 1, 0, 0, 0), -2);
        assert_eq!(anchor(b"a", &mut out), 0);
        assert_eq!(out, [i32::MIN, 3, -1]);
        assert_eq!(owner.in_world("two".into()).0.placement(), here);
        assert_eq!(reorder(b"a", -1), 2);
        assert_eq!(
            owner.in_world("one".into()).0.placement(),
            Placement::default()
        );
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
