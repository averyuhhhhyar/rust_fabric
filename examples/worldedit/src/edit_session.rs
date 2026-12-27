// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! A WorldEdit operation records one history entry, even across many JNI
//! batches. Java counts write attempts (including repeated symmetry points)
//! separately from actual world changes.
pub(crate) mod biomes;
mod copy_count;
pub(crate) mod mining;
pub(crate) mod post_edit;
mod region;
pub(crate) mod reorder;
pub(crate) mod watchdog;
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Destination {
    Any,
    Immediate,
    Buffered,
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
    meter: watchdog::Meter,
    pending: Edits,
    deferred: reorder::Queue,
    entities: BlockEntities,
    history: ChangeSet,
    post: post_edit::PostEdit,
}

/// Apply the actor's current permission to read-only clipboard checks
/// and explicit side-effect requests as well as edit sessions.
pub(crate) fn change_limit(source: &mut Context, state: &mut LocalSession) -> Result<i32> {
    let config = crate::settings::load(source)?;
    let mut limit = state.change_limit.unwrap_or(config.default_change_limit);
    let max = config.max_change_limit;
    if max >= 0
        && (limit < 0 || limit > max)
        && !source.has_permission("worldedit:limit.unrestricted")?
    {
        crate::local_session::SessionLimit::Blocks.store(source, state, max)?;
        limit = max;
    }
    Ok(limit)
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
        let limit = change_limit(source, state)?;
        let change = ChangeSet::begin(source)?;
        let mut session = Self {
            limit: BlockLimit::new(limit),
            meter: watchdog::Meter::new(state.watchdog_disabled),
            source,
            state,
            pos,
            pending: Edits::default(),
            deferred: reorder::Queue::default(),
            entities: BlockEntities::default(),
            history: change,
            post: post_edit::PostEdit::default(),
        };
        let result = action(&mut session).and_then(|()| session.flush());
        // A later error must still release notifications for every completed prefix.
        let result = result.and(session.post.commit(session.source, session.state.effects));
        let affected = session.history.affected;
        // A failed later tile must not discard the history of earlier writes.
        let recorded = session
            .state
            .history
            .record(session.source, session.history);
        result.and(recorded).map(|()| affected)
    }

    pub(crate) fn occupants(
        &mut self,
        mut changes: crate::extent::entities::Changes,
    ) -> Result<usize> {
        self.flush()?;
        self.meter
            .direct(self.source, changes.created_roots(false))?;
        let result = changes.commit(self.source);
        if changes.is_recorded() {
            self.history.occupants.push(changes);
        }
        result
    }

    // A transfer boundary alone must not change the BlockMap traversal.
    // Keep NONE streaming when the existing memory budget fills.
    fn end_window(&mut self) -> Result<()> {
        if self.state.reorder == reorder::Reorder::Fast {
            return self.commit_direct();
        }
        if self.state.reorder == reorder::Reorder::None
            && self.deferred.would_overflow(&self.pending, &self.entities)
        {
            self.commit_direct()?;
        }
        self.deferred.push(&mut self.pending, &mut self.entities)
    }

    fn commit_direct(&mut self) -> Result<()> {
        let mode = self.state.reorder;
        if mode == reorder::Reorder::None {
            return std::mem::take(&mut self.deferred).write_plain(
                self.source,
                &mut self.meter,
                Some(&mut self.history),
                |at, raw| self.state.trace.world_result(at.into(), raw),
            );
        }
        let mut record = |edits: &Edits,
                          tags: &BlockEntities,
                          start: usize,
                          old: fabric::server::blocks::BlockBatch| {
            self.history.affected += old.states.len();
            for (row, ((at, after), raw)) in edits.iter().skip(start).zip(old.states).enumerate() {
                self.post.record(mode, at, after, raw);
                self.state.trace.world_result(at.into(), raw);
                if let Some(before) = StateId::from_raw(raw) {
                    self.history.record(
                        at,
                        before,
                        after,
                        old.entities.get(row),
                        tags.get(start + row),
                    );
                }
            }
        };
        if !self.pending.is_empty() {
            crate::history::write_batches(
                self.source,
                &self.pending,
                &self.entities,
                |start, old| {
                    record(&self.pending, &self.entities, start, old);
                },
            )?;
            self.entities.clear();
            self.pending.clear();
        }
        Ok(())
    }

    pub fn flush(&mut self) -> Result<()> {
        if self.state.reorder == reorder::Reorder::Multi {
            self.deferred.push(&mut self.pending, &mut self.entities)?;
            return std::mem::take(&mut self.deferred).write(
                self.source,
                &mut self.meter,
                Some(&mut self.history),
            );
        }
        if self.state.reorder == reorder::Reorder::None {
            self.end_window()?;
        }
        self.commit_direct()
    }
    /// The heightmap's top-surface probe must not consume edit budget
    /// or record a rejection. The actual write checks the mask again.
    pub(crate) fn accepts(
        &mut self,
        point: Point,
        state: StateId,
        brush: Option<&mut Mask>,
    ) -> Result<bool> {
        if let Some(global) = &mut self.state.mask
            && !global.at(&mut self.state.blocks, self.source, point, state)?
        {
            return Ok(false);
        }
        match brush {
            Some(mask) => mask.at(&mut self.state.blocks, self.source, point, state),
            None => Ok(true),
        }
    }

    pub fn destination(&self) -> Destination {
        if self.state.mask.is_none() {
            Destination::Any
        } else if self.state.reorder == reorder::Reorder::None {
            Destination::Immediate
        } else {
            Destination::Buffered
        }
    }

    /// A restore's first mask test happens before snapshot I/O and does
    /// not consume the edit limit. Rejected rows must not request chunks.
    pub fn visit_destinations(
        &mut self,
        mut points: impl Iterator<Item = Point>,
        mut include: impl FnMut(Point, Option<StateId>),
    ) -> Result<()> {
        let buffered = self.destination() == Destination::Buffered;
        let Some(mask) = &mut self.state.mask else {
            for p in points {
                include(p, None);
            }
            return Ok(());
        };
        let mut coords = Vec::new();
        let mut states = Vec::new();
        loop {
            coords.clear();
            coords.extend(points.by_ref().take(BATCH).map(|p| [p.x, p.y, p.z]));
            if coords.is_empty() {
                return Ok(());
            }
            states.resize(coords.len(), -1);
            self.source.snapshot_points_into(&coords, &mut states)?;
            for (&[x, y, z], &raw) in coords.iter().zip(&states) {
                if let Some(id) = StateId::from_raw(raw)
                    && mask.at(&mut self.state.blocks, self.source, Point::new(x, y, z), id)?
                {
                    include(Point::new(x, y, z), buffered.then_some(id));
                }
            }
        }
    }

    pub fn set_pattern(
        &mut self,
        p: Point,
        pattern: &mut Pattern,
        before: Option<StateId>,
    ) -> Result<()> {
        let sample = pattern.sample_at(p, self.source, &mut self.state.blocks, before)?;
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
            let rejected = !self.accepts(p, previous, brush)?;
            self.state.trace.record(p, rejected);
            if rejected {
                return Ok(false);
            }
        } else {
            self.state.trace.record(p, false);
        }
        Ok(true)
    }

    fn enqueue(&mut self, p: Point, state: StateId, tag: Option<&Arc<[u8]>>) -> Result<()> {
        // ChangeSetExtent reads the old state before setting the new
        // state. A buffered write reaches the world in the final plan.
        self.meter.operation(
            self.source,
            2,
            1 + u8::from(self.state.reorder == reorder::Reorder::Fast),
        )?;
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
            if self.state.mask.is_none() && filter.is_none() && !pattern.reads_blocks() {
                return selection
                    .points()
                    .try_for_each(|p| self.set_pattern(p, pattern, None));
            }
            return self.set_masked_region(&selection, pattern, filter);
        }
        if self.state.mask.is_none() && filter.is_none() && !pattern.reads_blocks() {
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
                    && !mask.at(&mut self.state.blocks, self.source, p, current)?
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
