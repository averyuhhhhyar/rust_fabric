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
    regions::CuboidRegion,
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
    pub region: CuboidRegion,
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
    pub fn capture(source: &mut Context, region: CuboidRegion, origin: Point) -> Result<Self> {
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
            region,
            origin,
            states,
            biomes: None,
            entities,
        })
    }

    pub fn capture_biomes(&mut self, source: &mut Context, cut: Option<&Palette>) -> Result<usize> {
        let mut biomes = BiomeVolume::capture(source, self.region)?;
        let mut count = biomes.cells.len();
        // ForwardExtentCopy consults the source mask for biomes only
        // when it also runs a source function, as in //cut.
        if let Some(mask) = cut {
            let skipped = self.states.iter().enumerate().filter_map(|(i, state)| {
                if mask.0[state].is_none() {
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
        let Some(data) = &self.biomes else {
            return Ok(0);
        };
        let rows = self
            .region
            .points()
            .zip(data.iter())
            .map(|(p, key)| (to + transform.point(p - self.origin, 0.), key));
        edit.paste_biomes(rows)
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

    /// A clipboard always has a value at every point in its cuboid. A source
    /// mask leaves explicit air and no block-entity tag at skipped positions.
    pub fn clear_unselected(&mut self, palette: &Palette, air: StateId) -> usize {
        let mut count = 0;
        for (index, state) in self.states.iter_mut().enumerate() {
            if palette.0[state].is_some() {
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
            transform_point(self.region.min()),
            transform_point(self.region.max()),
        )
    }

    pub fn selected<'a>(
        &'a self,
        palette: &'a Palette,
    ) -> impl Iterator<Item = (usize, Point, StateId)> + 'a {
        self.region
            .points()
            .zip(&self.states)
            .enumerate()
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

    fn state(raw: i32) -> StateId {
        StateId::from_raw(raw).unwrap()
    }

    #[test]
    fn filtering_removes_omitted_tags_and_transform_uses_the_placement_origin() {
        let region = CuboidRegion::new(Point::new(30, 160, 30), Point::new(32, 160, 32));
        let origin = Point::new(32, 160, 32);
        let mut clip = BlockArrayClipboard {
            region,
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
