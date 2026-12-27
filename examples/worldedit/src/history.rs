// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Edit history from LocalSession and ChangeSetExtent. Retain block states
//! densely and block-entity payloads sparsely. Both undo and redo replay the
//! original write order, reversing it for undo to handle overlapping moves.
mod biomes;
mod live;
use crate::{
    Result,
    edit_session::{
        post_edit::PostEdit,
        reorder::{self, Reorder},
    },
    util::side_effect_set::SideEffectSet,
};
use biomes::BiomeChanges;
use fabric::java::{JObject, Java};
use fabric::server::{
    biomes::BiomeEdits,
    blocks::{BlockBatch, BlockEntities, BlockPos, Edits, MAX_ENTITY_BYTES, StateId},
    commands::Context,
};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
};

pub(crate) const BATCH: usize = 65_536;

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.HistoryWorld",
    name = "identify",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;)J"
)]
fn identify(java: &mut Java, level: &JObject<'_>) -> fabric::Result<i64> {}

fn unavailable() -> crate::Error {
    crate::Error::message("The original world for this edit is unavailable.")
}

#[derive(Debug)]
struct BlockChange {
    at: BlockPos,
    before: StateId,
    after: StateId,
}

pub(crate) type StageRow<'a> = (BlockPos, StateId, Option<&'a Arc<[u8]>>);

type Tags = BTreeMap<usize, Arc<[u8]>>;

#[derive(Default, Debug)]
pub(crate) struct ChangeSet {
    dimension: Arc<str>,
    instance: i64,
    live: Option<live::Ticket>,
    blocks: Vec<BlockChange>,
    biomes: Vec<BiomeChanges>,
    pub(crate) occupants: Vec<crate::extent::entities::Changes>,
    before: Tags,
    after: Tags,
    tag_bytes: usize,
    pub affected: usize,
}

impl ChangeSet {
    pub(crate) fn begin(source: &mut Context) -> Result<Self> {
        let instance = source.with_level_java(identify)?;
        if instance <= 0 {
            return Err(unavailable());
        }
        Ok(Self {
            dimension: source.dimension()?.into(),
            instance,
            ..Self::default()
        })
    }

    fn require_world(&self, instance: i64) -> Result<()> {
        if instance <= 0 || self.instance != instance {
            return Err(unavailable());
        }
        Ok(())
    }

    /// Record only completed writes from an interrupted multi-stage operation.
    /// Neighbor updates can already have replaced the state at a later row,
    /// so the first write per position needs the pre-stage snapshot.
    pub(crate) fn record_partial_stages<'a>(
        &mut self,
        original: impl Iterator<Item = StageRow<'a>>,
        completed: impl Iterator<Item = StageRow<'a>>,
    ) {
        let mut seen: std::collections::HashMap<_, _> = original
            .map(|(at, state, tag)| (at, (state, tag)))
            .collect();
        for (at, after, next) in completed {
            if let Some((old, tag)) = seen.insert(at, (after, next)) {
                self.affected += usize::from(old != after);
                self.record(at, old, after, tag, next);
            }
        }
    }

    pub fn record(
        &mut self,
        at: BlockPos,
        before: StateId,
        after: StateId,
        old: Option<&Arc<[u8]>>,
        new: Option<&Arc<[u8]>>,
    ) {
        let index = self.blocks.len();
        self.blocks.push(BlockChange { at, before, after });
        if let Some(tag) = old {
            self.tag_bytes += tag.len();
            self.before.insert(index, Arc::clone(tag));
        }
        if let Some(tag) = new {
            self.tag_bytes += tag.len();
            self.after.insert(index, Arc::clone(tag));
        }
    }

    pub fn write_biomes(&mut self, source: &mut Context, edits: BiomeEdits) -> Result<()> {
        if !edits.is_empty() {
            self.biomes.push(BiomeChanges::write(source, edits)?);
        }
        Ok(())
    }

    fn bytes(&self) -> usize {
        if let Some(ticket) = &self.live {
            return ticket.charge;
        }
        // Include allocation capacity plus a conservative per-entry allowance
        // for the two maps. Shared payloads are counted for each edit.
        self.occupants
            .iter()
            .map(|entry| entry.bytes())
            .sum::<usize>()
            + self.blocks.capacity() * size_of::<BlockChange>()
            + self.tag_bytes
            + self.biomes.capacity() * size_of::<BiomeChanges>()
            + self.biomes.iter().map(BiomeChanges::bytes).sum::<usize>()
            + (self.before.len() + self.after.len()) * 64
    }

    fn replay(
        &mut self,
        source: &mut Context,
        redo: bool,
        mode: Reorder,
        effects: SideEffectSet,
        cached: &str,
        watchdog_disabled: bool,
    ) -> Result<()> {
        if let Some(ticket) = &self.live {
            return ticket.replay(source, redo, cached, self.instance, &mut self.occupants);
        }
        let mut post = PostEdit::default();
        let result = self.replay_changes(
            source,
            redo,
            mode,
            &mut post,
            &mut crate::edit_session::watchdog::Meter::new(watchdog_disabled),
        );
        result.and(post.commit(source, effects))
    }

    fn replay_changes(
        &mut self,
        source: &mut Context,
        redo: bool,
        mode: Reorder,
        post: &mut PostEdit,
        meter: &mut crate::edit_session::watchdog::Meter,
    ) -> Result<()> {
        let tags = if redo { &self.after } else { &self.before };
        if mode == Reorder::Multi {
            // Reject an oversized replay before changing entities or biomes.
            let encoded = tags.values().map(|tag| 8 + tag.len()).sum();
            reorder::check_size(self.blocks.len(), encoded)?;
        }
        if !redo {
            for changes in self.occupants.iter_mut().rev() {
                meter.direct(source, changes.created_roots(!redo))?;
                changes.replay(source, redo)?;
            }
            for changes in self.biomes.iter().rev() {
                meter.direct(source, changes.len())?;
                changes.undo(source)?;
            }
        }
        let mut queued = reorder::Queue::default();
        let mut write = |edits: &mut Edits, entities: &mut BlockEntities| {
            // Replay bypasses change tracking and does not read the
            // old block through ChangeSetExtent a second time.
            for _ in 0..edits.len() {
                meter.operation(source, 1, u8::from(mode == Reorder::Fast))?;
            }
            if mode != Reorder::Fast {
                if mode == Reorder::None && queued.would_overflow(edits, entities) {
                    std::mem::take(&mut queued).write_plain(source, meter, None, |_, _| {})?;
                }
                queued.push(edits, entities)
            } else {
                write_batches(source, edits, entities, |start, old| {
                    for ((at, after), previous) in edits.iter().skip(start).zip(old.states) {
                        post.record(mode, at, after, previous);
                    }
                })
            }
        };
        let mut edits = Edits::with_capacity(BATCH.min(self.blocks.len()));
        let mut entities = BlockEntities::default();
        let mut add = |(i, change): (usize, &BlockChange)| -> Result<()> {
            let tag = tags.get(&i);
            if edits.len() == BATCH
                || tag.is_some_and(|t| entities.encoded_len() + 8 + t.len() > MAX_ENTITY_BYTES)
            {
                write(&mut edits, &mut entities)?;
                edits.clear();
                entities.clear();
            }
            if let Some(tag) = tag {
                entities.insert(edits.len(), Arc::clone(tag))?;
            }
            edits.push(change.at, if redo { change.after } else { change.before });
            Ok(())
        };
        if redo {
            self.blocks.iter().enumerate().try_for_each(&mut add)?;
        } else {
            self.blocks
                .iter()
                .enumerate()
                .rev()
                .try_for_each(&mut add)?;
        }
        write(&mut edits, &mut entities)?;
        if mode == Reorder::None {
            queued.write_plain(source, meter, None, |_, _| {})?;
        } else {
            queued.write(source, meter, None)?;
        }
        if redo {
            for changes in &self.biomes {
                meter.direct(source, changes.len())?;
                changes.redo(source)?;
            }
            for changes in &mut self.occupants {
                meter.direct(source, changes.created_roots(!redo))?;
                changes.replay(source, redo)?;
            }
        }
        Ok(())
    }
}

#[derive(Default)]
pub(crate) struct History {
    past: VecDeque<ChangeSet>,
    future: Vec<ChangeSet>,
}

impl History {
    // Large regions can otherwise multiply into gigabytes of actor-local
    // history. Always preserve the latest operation for at least one undo.
    const RETAINED_BYTES: usize = 96 * 1024 * 1024;

    pub fn remember(&mut self, change: ChangeSet) {
        self.remember_with_budget(
            change,
            Self::RETAINED_BYTES,
            crate::settings::history_size(),
        );
    }

    // A redo interrupted during the final entity phase can still be retried
    // in place. Its confirmed writes must also survive a change of direction.
    fn has_partial_redo(&self) -> bool {
        self.future.last().is_some_and(|edit| {
            edit.occupants
                .iter()
                .any(crate::extent::entities::Changes::is_recorded)
        })
    }

    fn remember_with_budget(&mut self, change: ChangeSet, budget: usize, limit: usize) {
        // ChangeSetExtent records an edit even if every request returns false.
        if change.affected == 0
            && change.blocks.is_empty()
            && change.biomes.is_empty()
            && change.occupants.is_empty()
        {
            return;
        }
        if self.has_partial_redo()
            && let Some(applied) = self.future.pop()
        {
            self.past.push_back(applied);
        }
        self.future.clear();
        self.past.push_back(change);
        let mut bytes: usize = self.past.iter().map(ChangeSet::bytes).sum();
        // Never reserve based on the configured number. Bound even the
        // entries with no native payload, such as public API tickets.
        let limit = limit.min(Self::RETAINED_BYTES / size_of::<ChangeSet>());
        while self.past.len() > limit || (bytes > budget && self.past.len() > 1) {
            if let Some(old) = self.past.pop_front() {
                bytes -= old.bytes();
            }
        }
    }

    pub fn step(
        &mut self,
        source: &mut Context,
        redo: bool,
        mode: Reorder,
        effects: SideEffectSet,
        cached: &str,
        watchdog_disabled: bool,
    ) -> Result<bool> {
        self.step_with(redo, |change| {
            let dimension = Arc::clone(&change.dimension);
            // Preserve the undo actor and update policy. Never write into a
            // replacement level or fall back to the actor's present world.
            source
                .with_level(&dimension, |world| {
                    let instance = world.with_level_java(identify)?;
                    Ok(change.require_world(instance).and_then(|()| {
                        change.replay(world, redo, mode, effects, cached, watchdog_disabled)
                    }))
                })?
                .ok_or_else(unavailable)?
        })
    }

    fn step_with(
        &mut self,
        redo: bool,
        replay: impl FnOnce(&mut ChangeSet) -> Result<()>,
    ) -> Result<bool> {
        let reverse_partial = !redo && self.has_partial_redo();
        let next = if redo || reverse_partial {
            self.future.last_mut()
        } else {
            self.past.back_mut()
        };
        let Some(change) = next else { return Ok(false) };
        // Move the cursor only after all batches completed successfully.
        replay(change)?;
        if !redo {
            for changes in &mut change.occupants {
                changes.finish_undo();
            }
            if reverse_partial {
                // This edit is already next in line for a complete redo.
                return Ok(true);
            }
        }
        if redo {
            if let Some(change) = self.future.pop() {
                self.past.push_back(change);
            }
        } else if let Some(change) = self.past.pop_back() {
            self.future.push(change);
        }
        Ok(true)
    }
}

/// A previous block entity may fill the return buffer before all rows are
/// processed. Preserve the prefix before continuing with a fresh budget.
pub(crate) fn write_batches(
    source: &mut Context,
    edits: &Edits,
    entities: &BlockEntities,
    mut previous: impl FnMut(usize, BlockBatch),
) -> Result<()> {
    let mut start = 0;
    while start < edits.len() {
        let batch = source.apply_entity_window(edits, entities, start, MAX_ENTITY_BYTES)?;
        let resume = batch.next_row;
        previous(start, batch);
        let Some(next) = resume else { break };
        if next == start {
            return Err(crate::Error::message(
                "A block entity exceeds the undo buffer limit.",
            ));
        }
        start = next;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incomplete_stages_record_only_finished_rows_even_if_only_a_clear() {
        let id = |n| StateId::from_raw(n).unwrap();
        let a = BlockPos::new(1, 2, 3);
        let b = BlockPos::new(4, 5, 6);
        let tag: Arc<[u8]> = Arc::new([10, 0, 0, 0]);
        let next: Arc<[u8]> = Arc::from([10, 0, 0, 1, 0, 1, 65, 1, 0]);
        let before = [(a, id(4), None), (b, id(5), Some(&tag))];
        let physical = [(b, id(0), None), (a, id(7), None), (b, id(8), Some(&next))];
        for n in 0..=3 {
            let mut history = ChangeSet::default();
            history.record_partial_stages(before.into_iter(), physical.into_iter().take(n));
            assert_eq!(history.affected, n);
            assert_eq!(history.blocks.len(), n);
            if n > 0 {
                let clear = &history.blocks[0];
                assert_eq!((clear.at, clear.before, clear.after), (b, id(5), id(0)));
                assert_eq!(history.before.get(&0), Some(&tag));
                if n < 3 {
                    assert!(history.after.is_empty());
                } else {
                    assert_eq!(history.after.get(&2), Some(&next));
                    assert!(!history.before.contains_key(&2));
                    assert_eq!(history.blocks[2].before, id(0));
                }
            }
            if n > 1 {
                let place = &history.blocks[1];
                assert_eq!((place.at, place.before, place.after), (a, id(4), id(7)));
            }
        }
    }
    fn edit(count: usize) -> ChangeSet {
        ChangeSet {
            affected: count,
            ..Default::default()
        }
    }

    #[test]
    fn actor_cursor_follows_edits_without_replaying_into_replacement_worlds() {
        let mut actor = crate::local_session::Actor::default();
        for (key, instance) in [("a", 11), ("b", 22)] {
            let mut row = edit(1);
            row.dimension = key.into();
            row.instance = instance;
            actor.in_world(key.into()).0.history.remember(row);
        }
        let history = &mut actor.in_world("a".into()).0.history;
        for wrong in [0, 11, 23] {
            assert!(
                history
                    .step_with(false, |row| row.require_world(wrong))
                    .is_err()
            );
            assert_eq!((history.past.len(), history.future.len()), (2, 0));
        }
        for (key, instance) in [("b", 22), ("a", 11)] {
            assert!(
                history
                    .step_with(false, |row| {
                        assert_eq!(row.dimension.as_ref(), key);
                        row.require_world(instance)
                    })
                    .unwrap()
            );
        }
        let history = &mut actor.in_world("b".into()).0.history;
        assert!(history.step_with(true, |_| Err(unavailable())).is_err());
        assert_eq!((history.past.len(), history.future.len()), (0, 2));
        assert!(
            history
                .step_with(true, |row| row.require_world(11))
                .unwrap()
        );
        history.remember(edit(1));
        assert!(history.future.is_empty());
    }

    #[test]
    fn interrupted_entity_redo_survives_undo_and_branching() {
        for branch in [false, true] {
            let mut history = History::default();
            history.remember(edit(1));
            history.future.push(edit(3));
            history.future.push(edit(2));
            let failed = history.step_with(true, |change| {
                change
                    .occupants
                    .push(crate::extent::entities::Changes::interrupted_redo());
                Err(unavailable())
            });
            assert!(failed.is_err());
            history.remember(edit(0));
            assert!(history.has_partial_redo());
            if branch {
                history.remember(edit(4));
                assert!(history.future.is_empty());
                assert_eq!(history.past.pop_back().unwrap().affected, 4);
            }
            assert!(history.step_with(false, |_| Err(unavailable())).is_err());
            assert!(
                history
                    .step_with(false, |row| {
                        assert_eq!(row.affected, 2);
                        assert!(row.occupants[0].is_recorded());
                        Ok(())
                    })
                    .unwrap()
            );
            assert!(!history.has_partial_redo());
            assert_eq!(history.past.back().unwrap().affected, 1);
            assert_eq!(history.future.last().unwrap().affected, 2);
            assert_eq!(history.future.len(), if branch { 1 } else { 2 });
        }
    }

    #[test]
    fn byte_budget_evicts_oldest_records_but_keeps_one_undo() {
        let mut history = History::default();
        for n in 1..=4 {
            let mut data = edit(n);
            data.tag_bytes = 1024;
            history.remember_with_budget(data, 2048, 15);
        }
        assert_eq!(history.past.len(), 2);
        assert_eq!(history.past[0].affected, 3);
        let mut huge = edit(5);
        huge.tag_bytes = 8192;
        history.remember_with_budget(huge, 2048, 15);
        assert_eq!(history.past.len(), 1);
        assert_eq!(history.past[0].affected, 5);
    }

    #[test]
    fn new_edits_invalidate_redo_and_empty_edits_do_not() {
        let mut history = History::default();
        for n in 1..=20 {
            history.remember(edit(n));
        }
        assert_eq!(history.past.len(), 15);
        assert_eq!(history.past[0].affected, 6);
        history.future.push(history.past.pop_back().unwrap());
        history.remember(edit(0));
        assert_eq!(history.future.len(), 1);
        history.remember(edit(1));
        assert!(history.future.is_empty());
    }

    #[test]
    fn configured_retention_applies_only_when_recording_a_new_edit() {
        let mut history = History::default();
        for n in 1..=40 {
            history.remember_with_budget(edit(n), usize::MAX, 33);
        }
        assert_eq!(history.past.len(), 33);
        assert_eq!(history.past[0].affected, 8);
        history.step_with(false, |_| Ok(())).unwrap();
        history.remember_with_budget(edit(0), usize::MAX, 15);
        assert_eq!(history.future.len(), 1);
        assert_eq!(history.past.len(), 32);
        history.remember_with_budget(edit(41), usize::MAX, 15);
        assert!(history.future.is_empty());
        assert_eq!(history.past.len(), 15);
        assert_eq!(history.past[0].affected, 26);
    }
}
