// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! A WorldEdit operation records one history entry, even across many JNI
//! batches. Java counts write attempts (including repeated symmetry points)
//! separately from actual world changes.
pub(crate) mod biomes;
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

pub(crate) struct EditSession<'a, 'env, 'local> {
    source: &'a mut Context<'env, 'local>,
    state: &'a mut LocalSession,
    pos: Position,
    pending: Edits,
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
        let mut session = Self {
            source,
            state,
            pos,
            pending: Edits::default(),
            entities: BlockEntities::default(),
            history: ChangeSet::default(),
        };
        let result = action(&mut session).and_then(|()| session.flush());
        let affected = session.history.affected;
        // A failed later tile must not discard the history of earlier writes.
        session.state.history.remember(session.history);
        result.map(|()| affected)
    }

    /// Make this edit's pending writes visible to a game-side generator.
    /// This preserves one undo entry across all the generated trees.
    pub fn flush(&mut self) -> Result<()> {
        if self.pending.is_empty() {
            return Ok(());
        }
        crate::history::write_batches(self.source, &self.pending, &self.entities, |start, old| {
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
        })?;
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

    pub fn set(&mut self, p: Point, state: StateId) -> Result<()> {
        self.set_known(p, state, None)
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
        if !p.in_world(self.pos) {
            return Ok(false);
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
                        return Ok(false);
                    };
                    value
                }
            };
            if !mask.test(&mut self.state.blocks, self.source, previous)? {
                return Ok(false);
            }
        }
        if let Some(tag) = tag {
            if self.entities.encoded_len() + 8 + tag.len() > MAX_ENTITY_BYTES {
                self.flush()?;
            }
            self.entities.insert(self.pending.len(), Arc::clone(tag))?;
        }
        self.pending.push(p.into(), state);
        if self.pending.len() == BATCH {
            self.flush()?;
        }
        Ok(true)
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
        if self.state.mask.is_none() && filter.is_none() {
            for p in region.points() {
                if !selection.contains(p) {
                    continue;
                }
                self.set(p, pattern.next())?;
            }
            return Ok(());
        }
        for tile in region.tiles() {
            let points = CuboidRegion::new(tile.min.into(), tile.max.into()).points();
            let snapshot = self.source.snapshot(tile)?;
            for (p, raw) in points.zip(snapshot) {
                if !selection.contains(p) {
                    continue;
                }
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
