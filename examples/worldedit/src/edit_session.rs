// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! A WorldEdit operation records one history entry, even across many JNI
//! batches. Java counts write attempts (including repeated symmetry points)
//! separately from actual world changes.
use crate::{
    Error, Result,
    function::{Mask, Pattern},
    local_session::{History, LocalSession},
    math::BlockVector3 as Point,
    regions::CuboidRegion,
};
use fabric::server::{
    blocks::{BlockPos, Edits, StateId, Volume},
    commands::{Context, Position},
};

// Keep an edit's working transfer arrays small even for a very large selection.
const BATCH: usize = 65_536;

#[derive(Debug)]
struct BlockChange {
    at: BlockPos,
    before: StateId,
    after: StateId,
}

#[derive(Default, Debug)]
pub(crate) struct ChangeSet {
    blocks: Vec<BlockChange>,
    affected: usize,
}

impl ChangeSet {
    pub fn is_empty(&self) -> bool {
        self.affected == 0
    }

    fn replay(&self, source: &mut Context, redo: bool) -> Result<()> {
        let mut edits = Edits::with_capacity(BATCH.min(self.blocks.len()));
        let mut add = |change: &BlockChange| -> Result<()> {
            edits.push(change.at, if redo { change.after } else { change.before });
            if edits.len() == BATCH {
                source.apply(&edits)?;
                edits.clear();
            }
            Ok(())
        };
        if redo {
            self.blocks.iter().try_for_each(&mut add)?;
        } else {
            self.blocks.iter().rev().try_for_each(&mut add)?;
        }
        source.apply(&edits)?;
        Ok(())
    }
}

impl History {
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

pub(crate) struct EditSession<'a, 'env, 'local> {
    source: &'a mut Context<'env, 'local>,
    state: &'a mut LocalSession,
    pos: Position,
    pending: Edits,
    history: ChangeSet,
}

impl<'a, 'env, 'local> EditSession<'a, 'env, 'local> {
    pub fn run(
        source: &'a mut Context<'env, 'local>,
        state: &'a mut LocalSession,
        pos: Position,
        action: impl FnOnce(&mut Self) -> Result<()>,
    ) -> Result<usize> {
        let mut session = Self {
            source,
            state,
            pos,
            pending: Edits::default(),
            history: ChangeSet::default(),
        };
        let result = action(&mut session).and_then(|()| session.flush());
        let affected = session.history.affected;
        // A failed later tile must not discard the history of earlier writes.
        session.state.history.remember(session.history);
        result.map(|()| affected)
    }

    fn flush(&mut self) -> Result<()> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let old = self.source.apply(&self.pending)?;
        self.history.affected += self.pending.len();
        self.history.blocks.extend(
            self.pending
                .iter()
                .zip(old)
                .filter_map(|((at, after), id)| {
                    Some(BlockChange {
                        at,
                        after,
                        before: StateId::from_raw(id)?,
                    })
                }),
        );
        self.pending.clear();
        Ok(())
    }

    pub fn set(&mut self, p: Point, state: StateId) -> Result<()> {
        self.set_known(p, state, None)
    }

    pub fn set_known(&mut self, p: Point, state: StateId, before: Option<StateId>) -> Result<()> {
        if !p.in_world(self.pos) {
            return Ok(());
        }
        if let Some(mask) = &mut self.state.mask {
            let previous = match before {
                Some(state) => state,
                None => {
                    let volume = Volume {
                        min: p.into(),
                        max: p.into(),
                    };
                    let raw = self.source.snapshot(volume)?;
                    let Some(value) = StateId::from_raw(raw[0]) else {
                        return Ok(());
                    };
                    value
                }
            };
            if !mask.test(&mut self.state.blocks, self.source, previous)? {
                return Ok(());
            }
        }
        self.pending.push(p.into(), state);
        if self.pending.len() == BATCH {
            self.flush()?;
        }
        Ok(())
    }

    pub fn set_blocks(
        &mut self,
        region: CuboidRegion,
        pattern: &mut Pattern,
        mut filter: Option<&mut Mask>,
    ) -> Result<()> {
        region.checked_len()?;
        if self.state.mask.is_none() && filter.is_none() {
            for p in region.points() {
                self.set(p, pattern.next())?;
            }
            return Ok(());
        }
        for tile in region.tiles() {
            let points = CuboidRegion::new(tile.min.into(), tile.max.into()).points();
            let snapshot = self.source.snapshot(tile)?;
            for (p, raw) in points.zip(snapshot) {
                let Some(current) = StateId::from_raw(raw) else {
                    continue;
                };
                if let Some(mask) = filter.as_deref_mut()
                    && !mask.test(&mut self.state.blocks, self.source, current)?
                {
                    continue;
                }
                self.set_known(p, pattern.next(), Some(current))?;
            }
        }
        Ok(())
    }
}

/// Owned X/Z/Y state snapshot. No Java handle escapes the command callback.
pub(crate) fn read(source: &mut Context, region: CuboidRegion) -> Result<Vec<StateId>> {
    let mut states = Vec::with_capacity(region.checked_len()?);
    for tile in region.tiles() {
        for raw in source.snapshot(tile)? {
            states
                .push(StateId::from_raw(raw).ok_or_else(|| Error::message("Outside the world."))?);
        }
    }
    Ok(states)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_drops_the_oldest_edit_and_invalidates_redo_only_for_new_edits() {
        let mut history = History::default();
        for n in 1..=20 {
            history.remember(ChangeSet {
                affected: n,
                ..Default::default()
            });
        }
        assert_eq!(history.past.len(), 15);
        assert_eq!(history.past[0].affected, 6);
        history.future.push(history.past.pop_back().unwrap());
        history.remember(ChangeSet::default());
        assert_eq!(history.future.len(), 1);
        history.remember(ChangeSet {
            affected: 1,
            ..Default::default()
        });
        assert!(history.future.is_empty());
    }
}
