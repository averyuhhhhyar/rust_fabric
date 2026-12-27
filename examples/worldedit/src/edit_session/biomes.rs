// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! BiomeReplace and RegionMaskingFilter. Resolve block masks through the
//! ordinary block catalog. Biome-only matches operate on one tile's slots.
use super::{BATCH, CuboidRegion, EditSession, Mask, Point, Result, StateId};
use fabric::server::biomes::{Biome, BiomeEdits};

pub(crate) enum Filter {
    All,
    Blocks(Mask),
    Biomes { accepted: Vec<Biome>, invert: bool },
}

impl EditSession<'_, '_, '_> {
    pub fn replace_biomes(
        &mut self,
        selection: &crate::regions::Selection,
        mut filter: Filter,
        target: &Biome,
    ) -> Result<usize> {
        let region = selection.bounds;
        region.checked_len()?;
        let mut changed = 0;
        for tile in region.tiles() {
            let by_biome = if let Filter::Biomes { accepted, invert } = &filter {
                let batch = self.source.snapshot_biomes(tile)?;
                let matches: Vec<_> = batch
                    .palette()
                    .iter()
                    .map(|key| accepted.contains(key) != *invert)
                    .collect();
                if !matches.iter().any(|&yes| yes) {
                    continue;
                }
                Some((batch, matches))
            } else {
                None
            };
            let by_block = self.state.mask.is_some() || matches!(&filter, Filter::Blocks(_));
            let blocks = if by_block {
                self.source.snapshot(tile)?
            } else {
                Vec::new()
            };
            let points = CuboidRegion::new(tile.min.into(), tile.max.into()).points();
            let mut edits = BiomeEdits::default();
            for (i, p) in points.enumerate() {
                if !p.in_world(self.pos) || !selection.contains(p) {
                    continue;
                }
                if let Some((batch, matches)) = &by_biome
                    && matches.get(batch.slots()[i] as usize) != Some(&true)
                {
                    continue;
                }
                if by_block {
                    let Some(state) = StateId::from_raw(blocks[i]) else {
                        continue;
                    };
                    if let Filter::Blocks(mask) = &mut filter
                        && !mask.at(&mut self.state.blocks, self.source, p, state)?
                    {
                        continue;
                    }
                    if let Some(mask) = &mut self.state.mask {
                        let accepted = mask.at(&mut self.state.blocks, self.source, p, state)?;
                        self.state.trace.record_biome(p, !accepted);
                        if !accepted {
                            continue;
                        }
                    }
                }
                self.meter.operation(self.source, 2, 2)?;
                edits.push(p.into(), target)?;
            }
            changed += edits.len();
            self.history.write_biomes(self.source, edits)?;
        }
        Ok(changed)
    }

    /// A clipboard may produce non-contiguous destinations. Batch any
    /// destination mask reads in the same order, retaining overlap semantics.
    pub fn paste_biomes<'a>(
        &mut self,
        rows: impl Iterator<Item = (Point, &'a Biome)>,
    ) -> Result<usize> {
        self.paint_biomes(rows, None)
    }

    pub fn paint_biomes<'a>(
        &mut self,
        rows: impl Iterator<Item = (Point, &'a Biome)>,
        brush: Option<&mut Mask>,
    ) -> Result<usize> {
        self.flush()?;
        self.paint(rows.map(|(at, biome)| (at, biome, None)), brush)
    }

    /// A move or stack may have already resolved the global mask for
    /// this exact destination while copying a block. None requires a
    /// fresh check, including biomes without a corresponding block.
    pub fn copy_biomes<'a>(
        &mut self,
        rows: impl Iterator<Item = (Point, &'a Biome, Option<bool>)>,
    ) -> Result<usize> {
        // WorldEdit's BatchingExtent holds block changes until after
        // biome masks run. Omitted source states can share a destination
        // with a copied block after rotation. Preserve that earlier view.
        let result = self.paint(rows, None);
        if result.is_err() {
            self.flush()?;
        }
        result
    }

    fn paint<'a>(
        &mut self,
        rows: impl Iterator<Item = (Point, &'a Biome, Option<bool>)>,
        mut brush: Option<&mut Mask>,
    ) -> Result<usize> {
        let pos = self.pos;
        let mut rows = rows.filter(move |(p, _, _)| p.in_world(pos));
        let mut changed = 0;
        let mut points = Vec::new();
        let mut states = Vec::new();
        let mut batch = Vec::new();
        loop {
            for (at, key, known) in rows.by_ref() {
                // A cached rejection already touched this point in the
                // block pass. Keep it out of reads and the biome batch.
                if known == Some(false) {
                    self.state.trace.record_biome(at, true);
                    continue;
                }
                batch.push((at, key, known));
                if batch.len() == BATCH {
                    break;
                }
            }
            if batch.is_empty() {
                break;
            }
            let mut edits = BiomeEdits::with_capacity(batch.len());
            if brush.is_some() || self.state.mask.is_some() {
                points.extend(
                    batch
                        .iter()
                        .filter(|(_, _, known)| known.is_none())
                        .map(|(p, _, _)| [p.x, p.y, p.z]),
                );
                states.resize(points.len(), -1);
                if !points.is_empty() {
                    self.source.snapshot_points_into(&points, &mut states)?;
                }
                let mut unchecked = states.iter();
                for (at, key, known) in batch.drain(..) {
                    if known.is_some() {
                        self.state.trace.record_biome(at, false);
                        self.meter.operation(self.source, 2, 2)?;
                        edits.push(at.into(), key)?;
                        continue;
                    }
                    let &raw = unchecked.next().expect("one state per unchecked position");
                    let Some(state) = StateId::from_raw(raw) else {
                        continue;
                    };
                    let accepted = self.accepts(at, state, brush.as_deref_mut())?;
                    self.state.trace.record_biome(at, !accepted);
                    if !accepted {
                        continue;
                    }
                    self.meter.operation(self.source, 2, 2)?;
                    edits.push(at.into(), key)?;
                }
                points.clear();
            } else {
                for (at, key, _) in batch.drain(..) {
                    self.meter.operation(self.source, 2, 2)?;
                    edits.push(at.into(), key)?;
                }
            }
            changed += edits.len();
            self.history.write_biomes(self.source, edits)?;
        }
        Ok(changed)
    }
}

// CoreMcWorld.regenForWorld calls setBlock then setBiome for each
// position. BatchingExtent holds blocks until commit, so both mask
// attempts observe the old state. Only the block consumes the allowance.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TerrainMask {
    None,
    State,
    Positioned,
}
impl TerrainMask {
    fn lookahead(self, remaining: usize) -> usize {
        match self {
            Self::State => remaining.min(BATCH),
            Self::Positioned | Self::None => 0,
        }
    }

    fn accepts_biome(self, accepted: bool, retest: impl FnOnce() -> Result<bool>) -> Result<bool> {
        // Random, expression and neighbor predicates have an independent
        // second call even when the preceding block was rejected.
        if self == Self::Positioned {
            retest()
        } else {
            Ok(accepted)
        }
    }
}

// Enough for a 2 × 2 chunk area at the maximum supported noise height.
// The generation packet and live edit transfers have separate bounds.
pub(crate) const MAX_TERRAIN_CELLS: usize = 32 * 512 * 32;

fn terrain_page(
    rows: &mut impl Iterator<Item = (usize, Point)>,
    page: &mut Vec<(usize, Point)>,
    remaining: usize,
) -> bool {
    page.clear();
    // If exhausted, request just the point which will trip the limit.
    // No snapshot or mask evaluation is allowed for that point.
    page.extend(rows.take(remaining.clamp(1, BATCH)));
    !page.is_empty()
}

impl EditSession<'_, '_, '_> {
    pub(crate) fn regenerate(
        &mut self,
        terrain: &crate::extent::clipboard::BlockArrayClipboard,
        rows: impl Iterator<Item = (usize, Point)>,
    ) -> Result<()> {
        if terrain.states.len() > MAX_TERRAIN_CELLS {
            return Err(crate::Error::message("Invalid terrain dimensions."));
        }
        let mask = match &self.state.mask {
            None => TerrainMask::None,
            Some(m) if m.filter.is_none() => TerrainMask::State,
            Some(_) => TerrainMask::Positioned,
        };
        let pos = self.pos;
        let mut rows = rows.filter(move |(_, p)| p.in_world(pos));
        let mut page = Vec::new();
        let mut old = Vec::new();
        let mut points = Vec::new();
        // A transfer boundary must not let later masks observe committed
        // blocks from an earlier page. Hold only the original dense indices.
        // The two sets can differ with random or other positioned masks.
        let mut blocks = Vec::new();
        let mut biomes = Vec::new();
        let mut result = Ok(());
        'pages: loop {
            let remaining = self
                .limit
                .as_ref()
                .map_or(usize::MAX, |limit| limit.remaining as usize);
            if !terrain_page(&mut rows, &mut page, remaining) {
                break;
            }
            let n = mask.lookahead(remaining).min(page.len());
            if n != 0 {
                points.clear();
                points.extend(page[..n].iter().map(|(_, p)| [p.x, p.y, p.z]));
                old.resize(n, -1);
                self.source.snapshot_points_into(&points, &mut old)?;
            }
            for (ordinal, &(index, point)) in page.iter().enumerate() {
                let before = if remaining == 0 || mask == TerrainMask::None {
                    None
                } else {
                    let raw = if mask == TerrainMask::Positioned {
                        let mut value = [-1];
                        self.source
                            .snapshot_points_into(&[[point.x, point.y, point.z]], &mut value)?;
                        value[0]
                    } else {
                        old[ordinal]
                    };
                    Some(
                        StateId::from_raw(raw)
                            .ok_or_else(|| crate::Error::message("Outside the world."))?,
                    )
                };
                let block = match self.admit(point, before, None) {
                    Ok(accepted) => accepted,
                    Err(e @ crate::Error::ChangeLimit(_)) => {
                        result = Err(e);
                        break 'pages;
                    }
                    Err(error) => return Err(error),
                };
                if terrain.biomes.is_some() {
                    let allowed = mask.accepts_biome(block, || {
                        self.accepts(
                            point,
                            before.expect("positioned masks snapshot the current point"),
                            None,
                        )
                    })?;
                    self.state.trace.record_biome(point, !allowed);
                    if allowed {
                        biomes.push(index as u32);
                    }
                }
                if block {
                    blocks.push(index as u32);
                }
            }
        }
        let bounds = terrain.selection.bounds;
        if let Some(data) = &terrain.biomes {
            for batch in biomes.chunks(BATCH) {
                let mut edits = BiomeEdits::with_capacity(batch.len());
                for &index in batch {
                    let i = index as usize;
                    self.meter.operation(self.source, 2, 2)?;
                    edits.push(
                        bounds.point_at(i).into(),
                        &data.palette[data.cells[i] as usize],
                    )?;
                }
                self.history.write_biomes(self.source, edits)?;
            }
        }
        for index in blocks {
            let i = index as usize;
            self.enqueue(
                bounds.point_at(i),
                terrain.states[i],
                terrain.entities.get(&i),
            )?;
        }
        // The enclosing edit flushes on success only. A rejected next row
        // must leave the accepted prefix undoable, including its last page.
        if result.is_err() {
            self.flush()?;
        }
        result
    }
}

#[cfg(test)]
mod terrain_tests {
    use super::*;
    #[test]
    fn full_chunk_window_reads_no_overlimit_row_and_never_restarts_the_limit() {
        let region = CuboidRegion::new(Point::new(32, -64, 32), Point::new(47, 319, 47));
        for limit in [
            0,
            1,
            BATCH - 1,
            BATCH,
            BATCH + 1,
            98_303,
            98_304,
            usize::MAX,
        ] {
            let mut rows = (0..98_304).map(|i| (i, region.point_at(i)));
            let mut page = Vec::new();
            let mut read = 0;
            let mut rejected = None;
            while terrain_page(&mut rows, &mut page, limit - read) {
                let n = TerrainMask::State.lookahead(limit - read).min(page.len());
                if n == 0 {
                    assert_eq!(page.len(), 1);
                    rejected = Some(page[0].0);
                    break;
                }
                assert_eq!(n, page.len());
                for &(index, p) in &page {
                    assert_eq!(index, read);
                    assert_eq!(region.index(p), Some(read));
                    if index == BATCH {
                        assert_eq!(p, Point::new(32, 192, 32));
                    }
                    read += 1;
                }
            }
            assert_eq!(read, limit.min(98_304));
            assert_eq!(rejected, (limit < 98_304).then_some(limit));
        }
    }

    #[test]
    fn only_state_masks_read_the_admissible_prefix() {
        for remaining in [0, 1, 2, 65_535, 65_536, usize::MAX] {
            assert_eq!(
                TerrainMask::State.lookahead(remaining),
                remaining.min(65_536)
            );
            assert_eq!(TerrainMask::Positioned.lookahead(remaining), 0);
            assert_eq!(TerrainMask::None.lookahead(remaining), 0);
        }
    }
    #[test]
    fn biome_predicate_is_independent_for_positioned_masks() {
        for accepted in [false, true] {
            assert_eq!(
                TerrainMask::State
                    .accepts_biome(accepted, || panic!())
                    .unwrap(),
                accepted
            );
            assert_eq!(
                TerrainMask::Positioned
                    .accepts_biome(accepted, || Ok(!accepted))
                    .unwrap(),
                !accepted
            );
            assert!(
                TerrainMask::Positioned
                    .accepts_biome(accepted, || Err(crate::Error::ChangeLimit(7)))
                    .is_err()
            );
        }
    }
}
