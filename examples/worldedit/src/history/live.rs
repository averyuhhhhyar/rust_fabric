// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! A public EditSession can contain arbitrary user-defined Change objects.
//! Keep the original on the JVM. The actor's single cursor holds only the
//! identity of the owner session and an occurrence slot in that session.
use super::{ChangeSet, History, identify, unavailable};
use crate::{Error, Result, local_session};
use fabric::{
    java::{JByteArray, JObject, Java},
    server::commands::{Context, with_java_player},
};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub(super) struct Ticket {
    identity: Arc<str>,
    owner: i64,
    slot: i32,
}

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.LiveEdits",
    descriptor = "(Lnet/minecraft/commands/CommandSourceStack;Ljava/lang/String;JIZ)Z"
)]
fn command(
    java: &mut Java,
    source: &JObject<'_>,
    identity: &str,
    owner: i64,
    slot: i32,
    redo: bool,
) -> fabric::Result<bool> {
}

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.LiveEdits",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;Ljava/lang/String;J[B)V"
)]
fn retain(
    java: &mut Java,
    level: &JObject<'_>,
    identity: &str,
    owner: i64,
    mask: &JObject<'_>,
) -> fabric::Result<()> {
}

#[fabric::java_method(class = "dev.rustfabric.worldedit.LiveEdits")]
fn invoke(
    java: &mut Java,
    operation: &JObject<'_>,
    slot: i32,
    instance: i64,
) -> fabric::Result<bool> {
}

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.LiveEdits",
    descriptor = "(Ljava/lang/Object;Ljava/lang/String;JI[I)Z"
)]
fn materialize(
    java: &mut Java,
    request: &JObject<'_>,
    dimension: &str,
    instance: i64,
    slot: i32,
    rows: &JObject<'_>,
) -> fabric::Result<bool> {
}

// An API caller can inspect, mutate, retain and replay the returned edit.
// Transfer the exact block rows once, only when this is representable in a
// single bounded page. Never substitute a partial history for a richer edit.
fn transferable(change: &ChangeSet) -> bool {
    (1..=super::BATCH).contains(&change.blocks.len())
        && change.before.is_empty()
        && change.after.is_empty()
        && change.occupants.is_empty()
        && change.biomes.is_empty()
}

fn block_rows(change: &ChangeSet) -> Vec<[i32; 5]> {
    change
        .blocks
        .iter()
        .map(|row| {
            [
                row.at.x,
                row.at.y,
                row.at.z,
                row.before.raw(),
                row.after.raw(),
            ]
        })
        .collect()
}

impl Ticket {
    pub(super) fn replay(&self, source: &mut Context, redo: bool) -> Result<()> {
        if !source.with_source_java(|java, raw| {
            command(java, raw, &self.identity, self.owner, self.slot, redo)
        })? {
            return Err(unavailable());
        }
        Ok(())
    }
}

impl History {
    fn tickets(&self) -> impl Iterator<Item = &Ticket> {
        self.past
            .iter()
            .chain(&self.future)
            .filter_map(|change| change.live.as_ref())
    }

    // A player may request much more history than the default fifteen.
    // Keep one bit per allocated JVM occurrence, not per configured entry.
    fn mask(&self) -> Vec<i8> {
        let mut bytes = Vec::new();
        for ticket in self.tickets() {
            let slot = ticket.slot as usize;
            let index = slot / 8;
            if index >= bytes.len() {
                bytes.resize(index + 1, 0);
            }
            bytes[index] |= 1 << (slot % 8);
        }
        bytes
    }

    fn free(mask: &[i8]) -> i32 {
        for (i, byte) in mask.iter().enumerate() {
            if *byte != -1 {
                return (i * 8) as i32 + byte.trailing_ones() as i32;
            }
        }
        (mask.len() * 8) as i32
    }

    /// Release unreachable JVM entries on a native branch, budget eviction
    /// or explicit clear. No JNI call when a command retains the same slots.
    fn update(&mut self, source: &mut Context, change: impl FnOnce(&mut Self)) -> Result<()> {
        let Some(ticket) = self.tickets().next().cloned() else {
            change(self);
            return Ok(());
        };
        let prior = self.tickets().count();
        change(self);
        // Native record and clear can only remove tickets.
        if self.tickets().count() != prior {
            let mask = self.mask();
            source.with_level_java(|java, level| {
                let bits = java.env.new_byte_array(mask.len())?;
                if !mask.is_empty() {
                    bits.set_region(java.env, 0, &mask)?;
                }
                retain(java, level, &ticket.identity, ticket.owner, &bits)
            })?;
        }
        Ok(())
    }

    pub(crate) fn record(&mut self, source: &mut Context, edit: ChangeSet) -> Result<()> {
        self.update(source, |history| history.remember(edit))
    }

    pub(crate) fn clear(&mut self, source: &mut Context) -> Result<()> {
        self.update(source, |history| *history = Self::default())
    }

    pub(crate) fn remove_owner(&mut self, owner: i64) {
        let keep = |row: &ChangeSet| row.live.as_ref().is_none_or(|ticket| ticket.owner != owner);
        self.past.retain(keep);
        self.future.retain(keep);
    }

    fn publish(
        &mut self,
        edit: ChangeSet,
        identity: Arc<str>,
        owner: i64,
        limit: usize,
    ) -> (i32, Vec<i8>) {
        let stale = self.tickets().find(|t| t.owner != owner).map(|t| t.owner);
        if let Some(stale) = stale {
            self.remove_owner(stale);
        }
        self.remember_with_budget(edit, Self::RETAINED_BYTES, limit);
        // Prune an abandoned redo branch before allocating the new occurrence.
        let kept = self.mask();
        let slot = Self::free(&kept);
        let Some(change) = self.past.back_mut() else {
            return (-1, kept);
        };
        change.live = Some(Ticket {
            identity,
            owner,
            slot,
        });
        (slot, kept)
    }
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.HistoryBindings")]
fn remember<'a>(
    java: &mut Java<'_, 'a>,
    player: JObject<'a>,
    owner: i64,
    dimension: String,
    instance: i64,
    limit: i32,
    retained: JObject<'a>,
) -> fabric::Result<i32> {
    if owner <= 0 || instance <= 0 || limit <= 0 {
        return Ok(-1);
    }
    let output = java.env.cast_local::<JByteArray>(retained)?;
    let capacity = output.len(java.env)?;
    let mut kept = Vec::new();
    let slot = with_java_player(java, &player, |source| {
        let Some(identity) = source.player_id()? else {
            return Ok(-1);
        };
        if source.with_level(&dimension, |world| world.with_level_java(identify))? != Some(instance)
        {
            return Ok(-1);
        }
        let actor = local_session::for_actor(identity.clone());
        let Ok(mut current) = actor.try_borrow_mut() else {
            return Ok(-1);
        };
        if current.current_mut().is_none() {
            current.in_world(source.dimension()?);
        }
        let Some(state) = current.current_mut() else {
            return Ok(-1);
        };
        let edit = ChangeSet {
            dimension: dimension.into(),
            instance,
            affected: 1,
            ..ChangeSet::default()
        };
        // Check the scratch array before publishing. The new slot itself
        // can be one past the Java array and grows that array on return.
        if state
            .history
            .tickets()
            .any(|t| t.owner == owner && t.slot as usize / 8 >= capacity)
        {
            return Ok(-1);
        }
        let (slot, bits) = state
            .history
            .publish(edit, identity.into(), owner, limit as usize);
        kept = bits;
        Ok(slot)
    })?;
    if !kept.is_empty() {
        output.set_region(java.env, 0, &kept)?;
    }
    Ok(slot.unwrap_or(-1))
}

/// Direct API replay keeps the caller's Actor, BlockBag and original edit
/// in Java. The exclusive actor borrow rejects recursive cursor movement.
#[fabric::java_export(class = "dev.rustfabric.worldedit.HistoryBindings")]
fn step<'a>(
    java: &mut Java<'_, 'a>,
    request: JObject<'a>,
    identity: String,
    owner: i64,
    redo: bool,
) -> fabric::Result<i32> {
    let Some(actor) = local_session::existing(&identity) else {
        return Ok(0);
    };
    let Ok(mut current) = actor.try_borrow_mut() else {
        return Ok(-1);
    };
    let Some(state) = current.current_mut() else {
        return Ok(0);
    };
    let mut failure = -1;
    let free = History::free(&state.history.mask());
    match state.history.step_with(redo, |change| {
        if change.live.is_none() {
            if !transferable(change) {
                failure = -2;
                return Err(unavailable());
            }
            let rows = block_rows(change);
            let cells = rows.as_flattened();
            let work = java.env.new_int_array(cells.len())?;
            work.set_region(java.env, 0, cells)?;
            if !materialize(
                java,
                &request,
                &change.dimension,
                change.instance,
                free,
                &work,
            )? {
                return Err(unavailable());
            }
            // The mutable public edit now owns this occurrence. Subsequent
            // command/API calls must replay that exact object, even after
            // observers change its ChangeSet or recording policy.
            change.live = Some(Ticket {
                identity: identity.into(),
                owner,
                slot: free,
            });
            change.blocks = Vec::new();
        }
        let ticket = change.live.as_ref().ok_or_else(unavailable)?;
        if ticket.owner != owner || !invoke(java, &request, ticket.slot, change.instance)? {
            return Err(unavailable());
        }
        Ok(())
    }) {
        Ok(changed) => Ok(i32::from(changed)),
        Err(Error::Game(error)) => Err(error),
        Err(_) => Ok(failure),
    }
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.HistoryBindings")]
fn clear(identity: String, owner: i64, retire: bool) -> bool {
    let Some(actor) = local_session::existing(&identity) else {
        return true;
    };
    let Ok(mut current) = actor.try_borrow_mut() else {
        if retire {
            // JVM clear(true) has released the objects even though the
            // cursor is in use. Never queue an ordinary recursive clear.
            local_session::defer_history_removal(&identity, owner);
        }
        return retire;
    };
    if let Some(state) = current.current_mut() {
        if retire {
            state.history.remove_owner(owner);
        } else {
            state.history = History::default();
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_complete_untagged_block_rows_cross_the_api() {
        use fabric::server::blocks::{BlockPos, StateId};
        let mut change = ChangeSet::default();
        assert!(!transferable(&change));
        let at = BlockPos::new(-42, 96, 103);
        let air = StateId::from_raw(0).unwrap();
        let stone = StateId::from_raw(1).unwrap();
        change.record(at, air, stone, None, None);
        change.record(at, stone, air, None, None);
        assert!(transferable(&change));
        assert_eq!(
            block_rows(&change),
            [[-42, 96, 103, 0, 1], [-42, 96, 103, 1, 0]]
        );
        let payload: Arc<[u8]> = Arc::from([10, 0, 0, 0]);
        change.before.insert(0, payload.clone());
        assert!(!transferable(&change));
        change.before.clear();
        change.after.insert(1, payload);
        assert!(!transferable(&change));
        change.after.clear();
        change
            .occupants
            .push(crate::extent::entities::Changes::interrupted_redo());
        assert!(!transferable(&change));
    }

    fn edit() -> ChangeSet {
        ChangeSet {
            affected: 1,
            ..ChangeSet::default()
        }
    }

    #[test]
    fn nested_detaches_prune_both_sides_without_discarding_native_edits() {
        local_session::clear();
        let owner = local_session::for_actor("a".into());
        {
            let mut actor = owner.borrow_mut();
            let history = &mut actor.in_world("home".into()).0.history;
            history.remember(edit());
            assert_eq!(history.publish(edit(), "a".into(), 10, 15), (0, vec![]));
            history.remember(edit());
            history.publish(edit(), "a".into(), 10, 15);
            history
                .step_with(false, |_| {
                    assert!(!clear("a".into(), 10, false));
                    for id in [9, 10, 10, 11] {
                        assert!(clear("a".into(), id, true));
                        assert!(
                            local_session::existing("a")
                                .unwrap()
                                .try_borrow_mut()
                                .is_err()
                        );
                    }
                    Ok(())
                })
                .unwrap();
            history.step_with(false, |_| Ok(())).unwrap();
            assert_eq!(history.mask(), vec![3]);
        }
        let other = local_session::for_actor("b".into());
        let mut other = other.borrow_mut();
        let unaffected = &mut other.in_world("home".into()).0.history;
        unaffected.publish(edit(), "b".into(), 10, 15);
        let again = local_session::existing("a").unwrap();
        assert!(std::rc::Rc::ptr_eq(&owner, &again));
        {
            let mut actor = again.borrow_mut();
            let history = &mut actor.in_world("away".into()).0.history;
            assert!(history.mask().is_empty());
            assert_eq!((history.past.len(), history.future.len()), (1, 1));
            assert_eq!(history.publish(edit(), "a".into(), 12, 15), (0, vec![]));
            assert!(clear("a".into(), 10, true));
        }
        let fresh = local_session::existing("a").unwrap();
        assert_eq!(
            fresh.borrow_mut().current_mut().unwrap().history.mask(),
            vec![1]
        );
        assert_eq!(unaffected.mask(), vec![1]);
        local_session::clear();
    }

    #[test]
    fn mixed_cursor_branches_without_reusing_a_retained_occurrence() {
        let mut history = History::default();
        let publish = |h: &mut History| h.publish(edit(), "actor".into(), 10, 15);
        assert_eq!(publish(&mut history), (0, vec![]));
        history.remember(edit());
        assert_eq!(publish(&mut history), (1, vec![1]));
        assert_eq!(history.mask(), vec![3]);
        assert!(
            history
                .step_with(false, |row| {
                    assert_eq!(row.live.as_ref().unwrap().slot, 1);
                    Ok(())
                })
                .unwrap()
        );
        assert!(
            history
                .step_with(false, |row| {
                    assert!(row.live.is_none());
                    Ok(())
                })
                .unwrap()
        );
        assert_eq!(history.mask(), vec![3]);
        assert_eq!(publish(&mut history), (1, vec![1]));
        assert!(history.future.is_empty());
        assert_eq!(history.past.len(), 2);
        history.step_with(false, |_| Ok(())).unwrap();
        history.remember(edit());
        assert_eq!(history.mask(), vec![1]);
        history.remove_owner(10);
        assert_eq!(history.past.len(), 1);
        assert!(history.past[0].live.is_none());
    }

    #[test]
    fn retirement_and_jvm_capacity_do_not_leak_across_owners() {
        let mut history = History::default();
        for i in 0..48 {
            let (next, bits) = history.publish(edit(), "actor".into(), 10, 15);
            assert_eq!(i % 15, next);
            assert_eq!(
                bits.get(next as usize / 8).copied().unwrap_or(0) & (1 << (next % 8)),
                0
            );
            assert_eq!(
                history.mask().iter().map(|b| b.count_ones()).sum::<u32>(),
                (i as u32 + 1).min(15)
            );
        }
        history.step_with(false, |_| Ok(())).unwrap();
        assert_eq!(history.publish(edit(), "actor".into(), 11, 15), (0, vec![]));
        history.remove_owner(10);
        assert_eq!(history.past.len(), 1);
        history.step_with(false, |_| Ok(())).unwrap();
        history.remove_owner(11);
        assert!(history.past.is_empty() && history.future.is_empty());
        for _ in 0..10 {
            history.publish(edit(), "actor".into(), 12, 2);
        }
        assert_eq!(history.mask(), vec![3]);
    }

    #[test]
    fn live_occurrences_cross_byte_and_word_boundaries_and_shrink_after_reload() {
        let mut history = History::default();
        for i in 0..140 {
            let (slot, mask) = history.publish(edit(), "a".into(), 4, 65);
            assert_eq!(slot, i % 65);
            assert_eq!(History::free(&mask), slot);
            assert_eq!(history.tickets().count(), ((i + 1) as usize).min(65));
        }
        for _ in 0..6 {
            history.step_with(false, |_| Ok(())).unwrap();
        }
        let (slot, mask) = history.publish(edit(), "a".into(), 4, 15);
        assert!(history.future.is_empty());
        assert_eq!(history.past.len(), 15);
        assert_eq!(slot, History::free(&mask));
        assert_eq!(mask.len(), 9);
        assert_eq!(History::free(&[-1, -1, -1, -1, -1, -1, -1, -1]), 64);
        assert_eq!(history.publish(edit(), "b".into(), 5, 15), (0, vec![]));
        assert_eq!(history.mask(), vec![1]);
    }
}
