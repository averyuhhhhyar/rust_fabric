// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! BlockArrayClipboard and ClipboardHolder. State IDs stay in the same order
//! as a bulk server read. Transforms remain lazy until paste or serialization.
use super::{biomes::BiomeVolume, block_transform};
use crate::{
    Error, Result,
    edit_session::EditSession,
    function::{BlockCatalog, Mask},
    math::{BlockVector3 as Point, transform::Transform},
    regions::{CuboidRegion, Selection},
};
use fabric::server::{blocks::StateId, commands::Context};
use std::{
    collections::{BTreeMap, HashMap, hash_map::Entry},
    sync::Arc,
};

#[derive(Clone)]
pub(crate) struct ClipboardHolder {
    pub data: Arc<BlockArrayClipboard>,
    pub transform: Transform,
}

impl From<BlockArrayClipboard> for ClipboardHolder {
    fn from(data: BlockArrayClipboard) -> Self {
        Self {
            data: Arc::new(data),
            transform: Transform::default(),
        }
    }
}

pub(crate) struct BlockArrayClipboard {
    pub selection: Selection,
    pub origin: Point,
    pub states: Vec<StateId>,
    pub biomes: Option<Arc<BiomeVolume>>,
    pub entities: BTreeMap<usize, Arc<[u8]>>,
}

/// Resolve each distinct source state once. A None destination omits the
/// voxel entirely, while an explicit air ID clears its destination.
pub(crate) struct Palette(HashMap<StateId, Option<StateId>>);

#[derive(Default)]
pub(crate) struct Filter {
    pub mask: Option<Mask>,
    pub ignore_air: bool,
    pub ignore_void: bool,
}

impl BlockArrayClipboard {
    pub fn capture(
        source: &mut Context,
        selection: impl Into<Selection>,
        origin: Point,
    ) -> Result<Self> {
        let selection = selection.into();
        let region = selection.bounds;
        let mut states = Vec::with_capacity(region.checked_len()?);
        let mut entities = BTreeMap::new();
        for tile in region.tiles() {
            let batch = source.snapshot_with_entities(tile)?;
            for (index, tag) in batch.entities.iter() {
                entities.insert(states.len() + index, Arc::clone(tag));
            }
            for id in batch.states {
                states.push(
                    StateId::from_raw(id).ok_or_else(|| Error::message("Outside the world."))?,
                );
            }
        }
        Ok(Self {
            selection,
            origin,
            states,
            biomes: None,
            entities,
        })
    }

    pub fn capture_biomes(&mut self, source: &mut Context, cut: Option<&Palette>) -> Result<usize> {
        let mut biomes = BiomeVolume::capture(source, self.selection.bounds)?;
        let mut count = biomes.cells.len();
        // ForwardExtentCopy consults the source mask for biomes only
        // when it also runs a source function, as in //cut.
        if cut.is_some() || !self.selection.is_cuboid() {
            let skipped = self
                .selection
                .bounds
                .points()
                .zip(&self.states)
                .enumerate()
                .filter_map(|(i, (point, state))| {
                    if !self.selection.contains(point)
                        || cut.is_some_and(|mask| mask.0[state].is_none())
                    {
                        count -= 1;
                        Some(i)
                    } else {
                        None
                    }
                });
            biomes.clear(skipped);
        }
        self.biomes = (count != 0).then(|| Arc::new(biomes));
        Ok(count)
    }

    pub fn paste_biomes(
        &self,
        edit: &mut EditSession,
        to: Point,
        transform: Transform,
    ) -> Result<usize> {
        self.paste_biomes_masked(edit, to, transform, None)
    }

    pub fn paste_biomes_masked(
        &self,
        edit: &mut EditSession,
        to: Point,
        transform: Transform,
        mask: Option<&mut Mask>,
    ) -> Result<usize> {
        let Some(data) = &self.biomes else {
            return Ok(0);
        };
        let rows = self
            .selection
            .bounds
            .points()
            .zip(data.iter())
            .filter(|(point, _)| self.selection.contains(*point))
            .map(|(p, key)| (to + transform.point(p - self.origin, 0.), key));
        edit.paint_biomes(rows, mask)
    }

    pub fn palette(
        &self,
        source: &mut Context,
        blocks: &mut BlockCatalog,
        transform: Transform,
        mut filter: Filter,
    ) -> Result<Palette> {
        let mut palette = HashMap::new();
        for &state in &self.states {
            let Entry::Vacant(entry) = palette.entry(state) else {
                continue;
            };
            if let Some(mask) = &mut filter.mask
                && !mask.test(blocks, source, state)?
            {
                entry.insert(None);
                continue;
            }
            let info = blocks.info(source, state)?;
            let target = if (filter.ignore_air && info.traits.air)
                || (filter.ignore_void && info.name == "minecraft:structure_void")
            {
                None
            } else if transform == Transform::default() {
                Some(state)
            } else {
                let mapped = block_transform::state(&info.name, transform);
                // A horizontal-only property may not admit a vertical value.
                Some(source.block_state(&mapped)?.unwrap_or(state))
            };
            entry.insert(target);
        }
        Ok(Palette(palette))
    }

    /// Skip positions outside the original region on paste. For schematic
    /// export, the bounding cuboid still needs air at all omitted positions.
    /// In contrast, masked positions inside the region paste as explicit air.
    pub fn clear_unselected(&mut self, palette: &Palette, air: StateId) -> usize {
        let mut count = 0;
        for (index, (point, state)) in self
            .selection
            .bounds
            .points()
            .zip(&mut self.states)
            .enumerate()
        {
            if self.selection.contains(point) && palette.0[state].is_some() {
                count += 1;
            } else {
                *state = air;
                self.entities.remove(&index);
            }
        }
        count
    }

    pub fn transformed_region(&self, to: Point, transform: Transform) -> CuboidRegion {
        let transform_point = |p| to + transform.point(p - self.origin, 0.);
        CuboidRegion::new(
            transform_point(self.selection.bounds.min()),
            transform_point(self.selection.bounds.max()),
        )
    }

    pub fn selected_states(&self) -> impl Iterator<Item = StateId> {
        self.selection
            .bounds
            .points()
            .zip(&self.states)
            .filter_map(|(point, &state)| self.selection.contains(point).then_some(state))
    }

    pub fn selected<'a>(
        &'a self,
        palette: &'a Palette,
    ) -> impl Iterator<Item = (usize, Point, StateId)> + 'a {
        self.selection
            .bounds
            .points()
            .zip(&self.states)
            .enumerate()
            .filter(|(_, (p, _))| self.selection.contains(*p))
            .filter_map(move |(index, (p, state))| Some((index, p, palette.0[state]?)))
    }

    pub fn paste(
        &self,
        edit: &mut EditSession,
        palette: &Palette,
        to: Point,
        transform: Transform,
        rounding_offset: f64,
    ) -> Result<usize> {
        let mut count = 0;
        for (index, p, state) in self.selected(palette) {
            let destination = to + transform.point(p - self.origin, rounding_offset);
            edit.set_full(destination, state, None, self.entities.get(&index))?;
            count += 1;
        }
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regions::{SelectionMode, Selector};

    fn state(raw: i32) -> StateId {
        StateId::from_raw(raw).unwrap()
    }

    #[test]
    fn shape_holes_are_omitted_on_paste_but_masked_voxels_inside_clear_the_target() {
        let mut selector = Selector::default();
        selector.switch(SelectionMode::Polygon { extend: false });
        selector.set(false, Point::ZERO).unwrap();
        selector.set(true, Point::EAST * 2).unwrap();
        selector.set(true, Point::SOUTH * 2).unwrap();
        let mut clip = BlockArrayClipboard {
            selection: selector.selection().unwrap(),
            origin: Point::ZERO,
            states: vec![state(1); 9],
            biomes: None,
            entities: BTreeMap::from([(4, Arc::from([1u8])), (8, Arc::from([2u8]))]),
        };
        clip.states[4] = state(2);
        let filter = Palette(HashMap::from([
            (state(1), Some(state(1))),
            (state(2), None),
        ]));
        assert_eq!(clip.clear_unselected(&filter, state(0)), 5);
        assert!(clip.entities.is_empty());
        assert_eq!(clip.states[8], state(0));
        assert_eq!(clip.selected_states().count(), 6);
        let paste = Palette(HashMap::from([
            (state(1), Some(state(1))),
            (state(0), Some(state(0))),
        ]));
        let targets = clip
            .selected(&paste)
            .map(|(i, _, id)| (i, id.raw()))
            .collect::<Vec<_>>();
        assert_eq!(targets, [(0, 1), (1, 1), (2, 1), (3, 1), (4, 0), (6, 1)]);
    }

    #[test]
    fn filtering_removes_omitted_tags_and_transform_uses_the_placement_origin() {
        let region = CuboidRegion::new(Point::new(30, 160, 30), Point::new(32, 160, 32));
        let origin = Point::new(32, 160, 32);
        let mut clip = BlockArrayClipboard {
            selection: region.into(),
            origin,
            states: vec![state(1); 9],
            biomes: None,
            entities: BTreeMap::from([(4, Arc::<[u8]>::from([10, 0, 0, 0]))]),
        };
        clip.states[4] = state(2);
        let palette = Palette(HashMap::from([
            (state(1), Some(state(1))),
            (state(2), None),
        ]));
        assert_eq!(clip.clear_unselected(&palette, state(0)), 8);
        assert_eq!(clip.states[4], state(0));
        assert!(clip.entities.is_empty());
        let transform = Transform::default().rotate(90., 0., 0.).flip(Point::EAST);
        assert_eq!(
            clip.transformed_region(origin, transform),
            CuboidRegion::new(Point::new(34, 160, 34), origin)
        );
    }
}
