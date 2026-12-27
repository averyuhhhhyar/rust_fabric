// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! A WorldEdit operation records one history entry, even across many JNI
//! batches. Java counts write attempts (including repeated symmetry points)
//! separately from actual world changes.
pub(crate) mod biomes;
pub(crate) mod mining;
mod region;
pub(crate) mod reorder;
use crate::{
    Error, Result,
    function::{BlockCatalog, Mask, Pattern},
    history::{BATCH, ChangeSet},
    local_session::LocalSession,
    math::BlockVector3 as Point,
    regions::CuboidRegion,
};
use fabric::server::{
    blocks::{BlockEntities, Edits, MAX_ENTITY_BYTES, StateId, Volume},
    commands::{Context, Position},
};

use std::sync::Arc;

/// A masked operation may skip its entire source tile when every
/// destination is excluded. Otherwise keep the live states for set_full.
pub(crate) enum Destination {
    Excluded,
    Any,
    Check(Vec<StateId>),
}

#[derive(Debug)]
struct BlockLimit {
    maximum: i32,
    remaining: i32,
}

impl BlockLimit {
    fn new(maximum: i32) -> Option<Self> {
        (maximum >= 0).then_some(Self {
            maximum,
            remaining: maximum,
        })
    }

    fn admit(&mut self) -> bool {
        if self.remaining == 0 {
            return false;
        }
        self.remaining -= 1;
        true
    }
}

pub(crate) struct EditSession<'a, 'env, 'local> {
    source: &'a mut Context<'env, 'local>,
    state: &'a mut LocalSession,
    pos: Position,
    limit: Option<BlockLimit>,
    pending: Edits,
    deferred: reorder::Queue,
    entities: BlockEntities,
    history: ChangeSet,
}

impl<'a, 'env, 'local> EditSession<'a, 'env, 'local> {
    pub fn registry(&mut self) -> (&mut Context<'env, 'local>, &mut BlockCatalog) {
        (self.source, &mut self.state.blocks)
    }

    pub fn run(
        source: &'a mut Context<'env, 'local>,
        state: &'a mut LocalSession,
        pos: Position,
        action: impl FnOnce(&mut Self) -> Result<()>,
    ) -> Result<usize> {
        let config = crate::settings::load(source)?;
        let mut limit = state.change_limit.unwrap_or(config.default_change_limit);
        let max = config.max_change_limit;
        if max >= 0
            && (limit < 0 || limit > max)
            && !source.has_permission("worldedit:limit.unrestricted")?
        {
            state.change_limit = Some(max);
            limit = max;
        }
        let change = ChangeSet::begin(source)?;
        let mut session = Self {
            limit: BlockLimit::new(limit),
            source,
            state,
            pos,
            pending: Edits::default(),
            deferred: reorder::Queue::default(),
            entities: BlockEntities::default(),
            history: change,
        };
        let result = action(&mut session).and_then(|()| session.flush());
        let affected = session.history.affected;
        // A failed later tile must not discard the history of earlier writes.
        session.state.history.remember(session.history);
        result.map(|()| affected)
    }

    pub(crate) fn occupants(
        &mut self,
        mut changes: crate::extent::entities::Changes,
    ) -> Result<usize> {
        self.flush()?;
        let result = changes.commit(self.source);
        if changes.is_recorded() {
            self.history.occupants.push(changes);
        }
        result
    }

    // A transfer limit never ends a logical multi-stage pass. Explicit
    // flushes still make edits visible before another game-side operation.
    fn end_window(&mut self) -> Result<()> {
        if self.state.reorder == reorder::Reorder::Multi {
            self.deferred.push(&mut self.pending, &mut self.entities)
        } else {
            self.flush()
        }
    }

    pub fn flush(&mut self) -> Result<()> {
        if self.state.reorder == reorder::Reorder::Multi {
            self.deferred.push(&mut self.pending, &mut self.entities)?;
            return std::mem::take(&mut self.deferred).write(self.source, Some(&mut self.history));
        }
        if !self.pending.is_empty() {
            crate::history::write_batches(
                self.source,
                &self.pending,
                &self.entities,
                |start, old| {
                    self.history.affected += old.states.len();
                    for (row, ((at, after), raw)) in
                        self.pending.iter().skip(start).zip(old.states).enumerate()
                    {
                        if let Some(before) = StateId::from_raw(raw) {
                            self.history.record(
                                at,
                                before,
                                after,
                                old.entities.get(row),
                                self.entities.get(start + row),
                            );
                        }
                    }
                },
            )?;
        }
        self.entities.clear();
        self.pending.clear();
        Ok(())
    }

    pub fn destination(&mut self, region: CuboidRegion) -> Result<Destination> {
        let Some(mask) = &mut self.state.mask else {
            return Ok(Destination::Any);
        };
        let states = read(self.source, region)?;
        for &state in &states {
            if mask.test(&mut self.state.blocks, self.source, state)? {
                return Ok(Destination::Check(states));
            }
        }
        Ok(Destination::Excluded)
    }

    pub fn set_pattern(
        &mut self,
        p: Point,
        pattern: &mut Pattern,
        before: Option<StateId>,
    ) -> Result<()> {
        let sample = pattern.sample(p);
        self.set_full(p, sample.state, before, sample.tag)
    }

    pub fn set_known(&mut self, p: Point, state: StateId, before: Option<StateId>) -> Result<()> {
        self.set_full(p, state, before, None)
    }

    pub fn set_full(
        &mut self,
        p: Point,
        state: StateId,
        before: Option<StateId>,
        tag: Option<&Arc<[u8]>>,
    ) -> Result<()> {
        self.queue(p, state, before, tag).map(|_| ())
    }

    /// Return whether the edit passed both the world and mask checks.
    /// Multi-step generators must only expose accepted writes to later steps.
    pub fn queue(
        &mut self,
        p: Point,
        state: StateId,
        before: Option<StateId>,
        tag: Option<&Arc<[u8]>>,
    ) -> Result<bool> {
        self.queue_masked(p, state, before, tag, None)
    }

    /// BrushTool intersects the brush and global masks inside the block
    /// limiter. Share a single pre-write state between both predicates.
    pub fn queue_masked(
        &mut self,
        p: Point,
        state: StateId,
        before: Option<StateId>,
        tag: Option<&Arc<[u8]>>,
        brush: Option<&mut Mask>,
    ) -> Result<bool> {
        if !self.admit(p, before, brush)? {
            return Ok(false);
        }
        self.enqueue(p, state, tag)?;
        Ok(true)
    }

    fn admit(
        &mut self,
        p: Point,
        before: Option<StateId>,
        brush: Option<&mut Mask>,
    ) -> Result<bool> {
        if !p.in_world(self.pos) {
            return Ok(false);
        }
        // BlockChangeLimiter wraps MaskingExtent. Count attempted writes,
        // including repeats and destinations rejected by the session mask.
        if let Some(limit) = &mut self.limit
            && !limit.admit()
        {
            let maximum = limit.maximum;
            // Preserve the accepted prefix and its undo record even when
            // the limit falls inside a pending JNI batch.
            self.flush()?;
            return Err(Error::ChangeLimit(maximum));
        }
        if self.state.mask.is_some() || brush.is_some() {
            let previous = match before {
                Some(state) => state,
                None => {
                    let volume = Volume {
                        min: p.into(),
                        max: p.into(),
                    };
                    let raw = self.source.snapshot(volume)?;
                    let Some(value) = StateId::from_raw(raw[0]) else {
                        return Ok(false);
                    };
                    value
                }
            };
            let rejected = if let Some(mask) = &mut self.state.mask {
                !mask.test(&mut self.state.blocks, self.source, previous)?
            } else {
                false
            };
            let rejected = rejected
                || if let Some(mask) = brush {
                    !mask.test(&mut self.state.blocks, self.source, previous)?
                } else {
                    false
                };
            self.state.trace.record(p, rejected);
            if rejected {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn enqueue(&mut self, p: Point, state: StateId, tag: Option<&Arc<[u8]>>) -> Result<()> {
        if let Some(tag) = tag {
            if self.entities.encoded_len() + 8 + tag.len() > MAX_ENTITY_BYTES {
                self.end_window()?;
            }
            self.entities.insert(self.pending.len(), Arc::clone(tag))?;
        }
        self.pending.push(p.into(), state);
        if self.pending.len() == BATCH {
            self.end_window()?;
        }
        Ok(())
    }

    /// Check masks and limits in the original resampling order. Only reorder
    /// admitted writes, so a limit still selects the same operation prefix.
    pub fn set_column(
        &mut self,
        column: &mut Vec<(Point, StateId, StateId)>,
        mut brush: Option<&mut Mask>,
        priority: impl Fn(StateId, StateId) -> u8,
    ) -> Result<()> {
        let mut count = 0;
        let mut result = Ok(());
        for i in 0..column.len() {
            let (point, before, _) = column[i];
            match self.admit(point, Some(before), brush.as_deref_mut()) {
                Ok(true) => {
                    column.swap(count, i);
                    count += 1;
                }
                Ok(false) => {}
                Err(error) => {
                    result = Err(error);
                    break;
                }
            }
        }
        column.truncate(count);
        column.sort_by_key(|&(_, before, after)| priority(before, after));
        for (point, _, next) in column.drain(..) {
            self.enqueue(point, next, None)?;
        }
        if result.is_err() {
            self.flush()?;
        }
        result
    }

    pub fn set_blocks(
        &mut self,
        selection: impl Into<crate::regions::Selection>,
        pattern: &mut Pattern,
        mut filter: Option<&mut Mask>,
    ) -> Result<()> {
        let selection = selection.into();
        let region = selection.bounds;
        region.checked_len()?;
        if !selection.is_cuboid() {
            if self.state.mask.is_none() && filter.is_none() {
                return selection
                    .points()
                    .try_for_each(|p| self.set_pattern(p, pattern, None));
            }
            return self.set_masked_region(&selection, pattern, filter);
        }
        if self.state.mask.is_none() && filter.is_none() {
            for p in region.points() {
                self.set_pattern(p, pattern, None)?;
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
                self.set_pattern(p, pattern, Some(current))?;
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
mod limit_tests {
    use super::BlockLimit;

    #[test]
    fn limits_are_per_operation_and_stop_before_the_first_excess_write() {
        assert!(BlockLimit::new(-1).is_none());
        for maximum in [0, 1, 2, 1000] {
            let mut limit = BlockLimit::new(maximum).unwrap();
            assert!((0..maximum).all(|_| limit.admit()));
            assert!(!limit.admit());
            assert!(!limit.admit());
            assert_eq!(limit.maximum, maximum);
        }
    }
}
