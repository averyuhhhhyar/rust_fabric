// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Edit history from LocalSession and ChangeSetExtent. Retain block states
//! densely and block-entity payloads sparsely. Both undo and redo replay the
//! original write order, reversing it for undo to handle overlapping moves.
mod biomes;
use crate::Result;
use biomes::BiomeChanges;
use fabric::server::{
    biomes::BiomeEdits,
    blocks::{BlockEntities, BlockPos, Edits, MAX_ENTITY_BYTES, StateId},
    commands::Context,
};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
};

pub(crate) const BATCH: usize = 65_536;

#[derive(Debug)]
struct BlockChange {
    at: BlockPos,
    before: StateId,
    after: StateId,
}

type Tags = BTreeMap<usize, Arc<[u8]>>;

#[derive(Default, Debug)]
pub(crate) struct ChangeSet {
    blocks: Vec<BlockChange>,
    biomes: Vec<BiomeChanges>,
    before: Tags,
    after: Tags,
    tag_bytes: usize,
    pub affected: usize,
}

impl ChangeSet {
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
        // Include allocation capacity plus a conservative per-entry allowance
        // for the two maps. Shared payloads are counted for each edit.
        self.blocks.capacity() * size_of::<BlockChange>()
            + self.tag_bytes
            + self.biomes.capacity() * size_of::<BiomeChanges>()
            + self.biomes.iter().map(BiomeChanges::bytes).sum::<usize>()
            + (self.before.len() + self.after.len()) * 64
    }

    fn replay(&self, source: &mut Context, redo: bool) -> Result<()> {
        if !redo {
            for changes in self.biomes.iter().rev() {
                changes.undo(source)?;
            }
        }
        let tags = if redo { &self.after } else { &self.before };
        let mut edits = Edits::with_capacity(BATCH.min(self.blocks.len()));
        let mut entities = BlockEntities::default();
        let mut add = |(i, change): (usize, &BlockChange)| -> Result<()> {
            let tag = tags.get(&i);
            if edits.len() == BATCH
                || tag.is_some_and(|t| entities.encoded_len() + 8 + t.len() > MAX_ENTITY_BYTES)
            {
                write_batches(source, &edits, &entities, |_, _| {})?;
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
        write_batches(source, &edits, &entities, |_, _| {})?;
        if redo {
            for changes in &self.biomes {
                changes.redo(source)?;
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
    const LIMIT: usize = 15;
    // Large regions can otherwise multiply into gigabytes of actor-local
    // history. Always preserve the latest operation for at least one undo.
    const RETAINED_BYTES: usize = 96 * 1024 * 1024;

    pub fn remember(&mut self, change: ChangeSet) {
        self.remember_with_budget(change, Self::RETAINED_BYTES);
    }

    fn remember_with_budget(&mut self, change: ChangeSet, budget: usize) {
        if change.affected == 0 && change.biomes.is_empty() {
            return;
        }
        self.future.clear();
        self.past.push_back(change);
        let mut bytes: usize = self.past.iter().map(ChangeSet::bytes).sum();
        while self.past.len() > Self::LIMIT || (bytes > budget && self.past.len() > 1) {
            if let Some(old) = self.past.pop_front() {
                bytes -= old.bytes();
            }
        }
    }

    pub fn step(&mut self, source: &mut Context, redo: bool) -> Result<bool> {
        let next = if redo {
            self.future.last()
        } else {
            self.past.back()
        };
        let Some(change) = next else { return Ok(false) };
        // Move the cursor only after all batches completed successfully.
        change.replay(source, redo)?;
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
    mut previous: impl FnMut(usize, fabric::server::blocks::BlockBatch),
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

    fn edit(count: usize) -> ChangeSet {
        ChangeSet {
            affected: count,
            ..Default::default()
        }
    }

    #[test]
    fn byte_budget_evicts_oldest_records_but_keeps_one_undo() {
        let mut history = History::default();
        for n in 1..=4 {
            let mut data = edit(n);
            data.tag_bytes = 1024;
            history.remember_with_budget(data, 2048);
        }
        assert_eq!(history.past.len(), 2);
        assert_eq!(history.past[0].affected, 3);
        let mut huge = edit(5);
        huge.tag_bytes = 8192;
        history.remember_with_budget(huge, 2048);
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
}
