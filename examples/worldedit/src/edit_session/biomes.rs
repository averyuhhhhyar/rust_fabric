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
                    edits.push(at.into(), key)?;
                }
                points.clear();
            } else {
                for (at, key, _) in batch.drain(..) {
                    edits.push(at.into(), key)?;
                }
            }
            changed += edits.len();
            self.history.write_biomes(self.source, edits)?;
        }
        Ok(changed)
    }
}
