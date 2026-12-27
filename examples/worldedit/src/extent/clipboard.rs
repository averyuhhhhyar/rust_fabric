// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! BlockArrayClipboard and ClipboardHolder. State IDs stay in the same order
//! as a bulk server read. Transforms remain lazy until paste or serialization.
use super::{biomes::BiomeVolume, block_transform};
use crate::{
    Error, Result,
    edit_session::{Destination, EditSession},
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
    /// Original file records for export. Obsolete block entities and
    /// source coordinates never enter a live placement through this map.
    pub archive: Arc<BTreeMap<usize, Arc<[u8]>>>,
}

impl From<BlockArrayClipboard> for ClipboardHolder {
    fn from(data: BlockArrayClipboard) -> Self {
        Self {
            data: Arc::new(data),
            transform: Transform::default(),
            archive: Default::default(),
        }
    }
}

pub(crate) struct BlockArrayClipboard {
    pub selection: Selection,
    pub origin: Point,
    pub states: Vec<StateId>,
    pub biomes: Option<Arc<BiomeVolume>>,
    /// Block entities indexed by block offset.
    pub entities: BTreeMap<usize, Arc<[u8]>>,
    /// Detached, movable entities from an in-game copy or cut.
    pub occupants: Vec<super::entities::Snapshot>,
    /// Imported records stay inert. Explicit entity paste validates a private copy.
    pub(crate) stored: Vec<super::entities::Stored>,
}

/// Resolve each distinct source state once. A None destination omits the
/// voxel entirely, while an explicit air ID clears its destination.
pub(crate) enum Palette {
    Identity,
    SkipVoid(StateId),
    Remapped(HashMap<StateId, Option<StateId>>),
    // A state can match a spatial predicate at one row and fail at another.
    // Store that answer separately from the (potentially shared) state map.
    Located(Box<Palette>, Accepted),
}

/// FactoryConverter wraps rotated clipboards in a BlockTransformExtent.
/// Reads stay in source coordinates, with properties already transformed.
#[derive(Clone, Copy)]
pub(crate) struct ClipboardView<'a> {
    data: &'a BlockArrayClipboard,
    palette: &'a Palette,
}

impl<'a> ClipboardView<'a> {
    pub(crate) fn block_at(self, point: Point) -> Option<StateId> {
        self.data
            .block_at(point)
            .map(|id| self.palette.transformed(id))
    }
    pub(crate) fn biome_at(self, point: Point) -> &'a str {
        self.data.biome_at(point)
    }
}

impl Palette {
    fn transformed(&self, state: StateId) -> StateId {
        match self {
            Self::Remapped(states) => states[&state].unwrap_or(state),
            Self::Located(base, _) => base.transformed(state),
            _ => state,
        }
    }
    pub(crate) fn restrict(&mut self, rows: Accepted) {
        match self {
            Self::Located(_, previous) => *previous = rows,
            _ => *self = Self::Located(Box::new(std::mem::replace(self, Self::Identity)), rows),
        }
    }

    pub(crate) fn destination(&self, index: usize, state: StateId) -> Option<StateId> {
        match self {
            Self::Identity => Some(state),
            Self::SkipVoid(id) => (state != *id).then_some(state),
            Self::Remapped(states) => states[&state],
            Self::Located(base, rows) => {
                if rows.get(index) == Some(true) {
                    base.destination(index, state)
                } else {
                    None
                }
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct Filter {
    pub mask: Option<Mask>,
    pub ignore_air: bool,
    pub ignore_void: bool,
}

impl Filter {
    pub(crate) fn take_located(&mut self) -> Option<Mask> {
        self.mask.take_if(|m| m.filter.is_some())
    }
}

/// Preserve row answers across flushes and replacement writes. Each bitset
/// takes one bit per source cell, at most 2 MiB per operation.
pub(crate) struct Accepted(Vec<u64>);

impl Accepted {
    pub(crate) fn new(count: usize) -> Result<Self> {
        let words = count.div_ceil(64);
        let mut bits = Vec::new();
        bits.try_reserve_exact(words)
            .map_err(|_| crate::Error::message("Clipboard too large."))?;
        bits.resize(words, 0);
        Ok(Self(bits))
    }

    pub(crate) fn record(&mut self, index: usize, accepted: bool) {
        if accepted && !self.0.is_empty() {
            self.0[index / 64] |= 1u64 << (index % 64);
        }
    }

    pub(crate) fn get(&self, index: usize) -> Option<bool> {
        self.0
            .get(index / 64)
            .map(|word| word & (1u64 << (index % 64)) != 0)
    }
}

impl BlockArrayClipboard {
    /// Original absolute coordinates are used even by rotated paste operations.
    /// An uncaptured row behaves like air, including inside a shape's bounding box.
    pub(crate) fn block_at(&self, point: Point) -> Option<StateId> {
        if !self.selection.contains(point) {
            return None;
        }
        self.selection.bounds.index(point).map(|i| self.states[i])
    }

    pub(crate) fn biome_at(&self, point: Point) -> &str {
        if let Some(volume) = &self.biomes
            && let Some(i) = self.selection.bounds.index(point)
        {
            volume.palette[volume.cells[i] as usize].key()
        } else {
            "minecraft:ocean"
        }
    }

    pub(crate) fn filter_rows(
        &self,
        source: &mut Context,
        blocks: &mut BlockCatalog,
        mask: &mut Mask,
        source_palette: Option<&Palette>,
    ) -> Result<Accepted> {
        let mut rows = Accepted::new(self.states.len())?;
        let extent = source_palette.map(|palette| ClipboardView {
            data: self,
            palette,
        });
        for (index, point) in self.selected_points() {
            let raw = self.states[index];
            let state = source_palette.map_or(raw, |palette| palette.transformed(raw));
            rows.record(index, mask.at_source(blocks, source, point, state, extent)?);
        }
        Ok(rows)
    }

    /// Bind to these exact records before opening an edit or arming a brush.
    pub(crate) fn entities_for_paste(
        &self,
        include: bool,
    ) -> Result<super::entities::imports::Paste> {
        super::entities::imports::Paste::bind(self, include)
    }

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
            occupants: Vec::new(),
            stored: Vec::new(),
            entities,
        })
    }

    pub fn capture_biomes(&mut self, source: &mut Context, cut: Option<&Palette>) -> Result<usize> {
        self.copy_biomes(source, cut, |_| true)
    }

    pub(crate) fn copy_biomes(
        &mut self,
        source: &mut Context,
        cut: Option<&Palette>,
        accept: impl Fn(Point) -> bool,
    ) -> Result<usize> {
        let mut biomes = BiomeVolume::capture(source, self.selection.bounds)?;
        let mut count = biomes.cells.len();
        // ForwardExtentCopy consults the source mask for biomes only
        // when it also runs a source function, as in //cut.
        let cut = cut.filter(|palette| !matches!(palette, Palette::Identity));
        if cut.is_some() || !self.selection.is_cuboid() {
            let skipped = self
                .selection
                .bounds
                .points()
                .zip(&self.states)
                .enumerate()
                .filter_map(|(i, (point, state))| {
                    if !self.selection.contains(point)
                        || !accept(point)
                        || cut.is_some_and(|mask| mask.destination(i, *state).is_none())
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
        let rows = self.selected_points().map(|(index, p)| {
            let key = &data.palette[data.cells[index] as usize];
            (to + transform.point(p - self.origin, 0.), key)
        });
        edit.paint_biomes(rows, mask)
    }

    pub fn palette(
        &self,
        source: &mut Context,
        blocks: &mut BlockCatalog,
        transform: Transform,
        filter: Filter,
    ) -> Result<Palette> {
        self.build_palette(source, blocks, transform, filter, false)
    }

    pub fn paste_palette(
        &self,
        source: &mut Context,
        blocks: &mut BlockCatalog,
        transform: Transform,
        filter: Filter,
    ) -> Result<Palette> {
        self.build_palette(source, blocks, transform, filter, true)
    }

    fn build_palette(
        &self,
        source: &mut Context,
        blocks: &mut BlockCatalog,
        transform: Transform,
        mut filter: Filter,
        detached: bool,
    ) -> Result<Palette> {
        let located = filter.take_located();
        let mut palette = self.state_palette(source, blocks, transform, filter)?;
        if let Some(mut mask) = located {
            let rows = self.filter_rows(source, blocks, &mut mask, detached.then_some(&palette))?;
            palette.restrict(rows);
        }
        Ok(palette)
    }

    fn state_palette(
        &self,
        source: &mut Context,
        blocks: &mut BlockCatalog,
        transform: Transform,
        mut filter: Filter,
    ) -> Result<Palette> {
        // A straight copy needs neither block metadata nor a pass over
        // the volume. An ordinary paste excludes only structure void.
        // Resolve its actual state, never reserve an ID in the clipboard.
        if transform == Transform::default() && filter.mask.is_none() && !filter.ignore_air {
            if !filter.ignore_void {
                return Ok(Palette::Identity);
            }
            if let Some(id) = source.block_state("minecraft:structure_void")?
                && blocks.info(source, id)?.name == "minecraft:structure_void"
            {
                return Ok(Palette::SkipVoid(id));
            }
        }
        let mut palette = HashMap::new();
        for &state in &self.states {
            let Entry::Vacant(entry) = palette.entry(state) else {
                continue;
            };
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
            if let Some(mask) = &mut filter.mask
                && !mask.test(blocks, source, target.unwrap_or(state))?
            {
                entry.insert(None);
            } else {
                entry.insert(target);
            }
        }
        Ok(Palette::Remapped(palette))
    }

    /// Skip positions outside the original region on paste. For schematic
    /// export, the bounding cuboid still needs air at all omitted positions.
    /// In contrast, masked positions inside the region paste as explicit air.
    pub fn clear_unselected(&mut self, palette: &Palette, air: StateId) -> usize {
        self.copy_blocks(palette, air, |_| true)
    }

    pub(crate) fn copy_blocks(
        &mut self,
        palette: &Palette,
        air: StateId,
        accept: impl Fn(Point) -> bool,
    ) -> usize {
        if matches!(palette, Palette::Identity) && self.selection.is_cuboid() {
            return self.states.len();
        }
        let mut count = 0;
        for (index, (point, state)) in self
            .selection
            .bounds
            .points()
            .zip(&mut self.states)
            .enumerate()
        {
            if self.selection.contains(point)
                && accept(point)
                && palette.destination(index, *state).is_some()
            {
                count += 1;
            } else {
                *state = air;
                self.entities.remove(&index);
            }
        }
        count
    }

    pub fn transformed_region(&self, to: Point, transform: Transform) -> CuboidRegion {
        // ClipboardCommands.paste keeps the offset fractional until
        // both corners have been transformed. Flooring the two source
        // positions independently can move a boundary after rotation.
        let min = self.selection.bounds.min();
        let apply = |point: Point| transform.vector([point.x, point.y, point.z].map(f64::from));
        let [x, y, z] = apply(min - self.origin);
        let [dx, dy, dz] = apply(self.selection.bounds.max() - min);
        let (x, y, z) = (
            x + f64::from(to.x),
            y + f64::from(to.y),
            z + f64::from(to.z),
        );
        let floor = |x: f64, y: f64, z: f64| {
            Point::new(x.floor() as i32, y.floor() as i32, z.floor() as i32)
        };
        CuboidRegion::new(floor(x, y, z), floor(x + dx, y + dy, z + dz))
    }

    pub fn selected_states(&self) -> impl Iterator<Item = StateId> {
        self.selected_points().map(|(index, _)| self.states[index])
    }

    /// ForwardExtentCopy visits the original region for blocks and biomes.
    /// Storage stays in X,Z,Y order, even when a region visits whole columns.
    pub(crate) fn selected_points(&self) -> impl Iterator<Item = (usize, Point)> {
        let dense = self.selection.is_cuboid();
        let bounds = self.selection.bounds;
        self.selection.points().enumerate().map(move |(row, p)| {
            let index = if dense {
                row
            } else {
                bounds.index(p).expect("region point inside clipboard")
            };
            (index, p)
        })
    }

    pub fn selected<'a>(
        &'a self,
        palette: &'a Palette,
    ) -> impl Iterator<Item = (usize, Point, StateId)> + 'a {
        self.selected_points()
            .filter_map(move |(i, p)| Some((i, p, palette.destination(i, self.states[i])?)))
    }

    pub fn paste(
        &self,
        edit: &mut EditSession,
        palette: &Palette,
        to: Point,
        transform: Transform,
        rounding_offset: f64,
    ) -> Result<usize> {
        self.paste_with_biomes(edit, palette, to, transform, rounding_offset, false)
            .map(|(blocks, _)| blocks)
    }

    pub fn paste_with_biomes(
        &self,
        edit: &mut EditSession,
        palette: &Palette,
        to: Point,
        transform: Transform,
        rounding_offset: f64,
        copy_biomes: bool,
    ) -> Result<(usize, usize)> {
        let biomes = self.biomes.as_ref().filter(|_| copy_biomes);
        let track = biomes.is_some() && edit.destination() != Destination::Any;
        let mut accepted = Accepted::new(if track { self.states.len() } else { 0 })?;
        let target = |p| to + transform.point(p - self.origin, rounding_offset);
        let mut count = edit.copy_count();
        for (i, p, state) in self.selected(palette) {
            let at = target(p);
            let admitted = edit.queue(at, state, None, self.entities.get(&i))?;
            accepted.record(i, admitted);
            if admitted {
                count.copied(edit, at, state)?;
            }
        }
        let count = count.finish(edit)?;
        let Some(data) = biomes else {
            return Ok((count, 0));
        };
        // PasteBuilder never installs a source function. Its biome pass
        // includes cells omitted by -a, -m or structure-void filtering.
        let rows = self.selected_points().map(|(i, p)| {
            let decision = accepted
                .get(i)
                .filter(|_| palette.destination(i, self.states[i]).is_some());
            (target(p), &data.palette[data.cells[i] as usize], decision)
        });
        Ok((count, edit.copy_biomes(rows)?))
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
    fn repeated_source_states_are_decided_individually_across_windows() {
        let size = 65539;
        let mut palette = Palette::Remapped(HashMap::from([
            (state(1), Some(state(6))),
            (state(2), None),
        ]));
        let mut rows = Accepted::new(size).unwrap();
        for i in [0, 65_535, 65_536, 65_538] {
            rows.record(i, true);
        }
        palette.restrict(rows);
        assert_eq!(palette.transformed(state(1)), state(6));
        assert_eq!(palette.transformed(state(2)), state(2));
        for i in 0..size {
            let matches = matches!(i, 0 | 65_535 | 65_536 | 65_538);
            assert_eq!(palette.destination(i, state(1)), matches.then(|| state(6)));
            assert_eq!(palette.destination(i, state(2)), None);
        }
        let mut next = Accepted::new(size).unwrap();
        next.record(1, true);
        palette.restrict(next);
        assert_eq!(palette.destination(0, state(1)), None);
        assert_eq!(palette.destination(1, state(1)), Some(state(6)));
    }

    #[test]
    fn direct_copy_keeps_air_void_and_tags_while_default_paste_excludes_only_void() {
        let mut clip = BlockArrayClipboard {
            occupants: Vec::new(),
            stored: Vec::new(),
            selection: CuboidRegion::new(Point::ZERO, Point::EAST * 3).into(),
            origin: Point::ZERO,
            states: vec![state(5), state(0), state(8), state(5)],
            biomes: None,
            entities: BTreeMap::from([(2, Arc::from([1u8]))]),
        };
        assert_eq!(clip.block_at(Point::ZERO), Some(state(5)));
        assert_eq!(clip.block_at(Point::EAST * 3), Some(state(5)));
        assert_eq!(clip.block_at(-Point::EAST), None);
        assert_eq!(clip.block_at(Point::UP), None);
        assert_eq!(clip.biome_at(Point::ZERO), "minecraft:ocean");
        let original = clip.states.clone();
        assert_eq!(clip.clear_unselected(&Palette::Identity, state(0)), 4);
        assert_eq!(clip.states, original);
        assert_eq!(&*clip.entities[&2], &[1]);
        for (direct, skip) in [
            (Palette::Identity, None),
            (Palette::SkipVoid(state(5)), Some(state(5))),
        ] {
            let slow = Palette::Remapped(
                original
                    .iter()
                    .map(|&id| (id, (Some(id) != skip).then_some(id)))
                    .collect(),
            );
            assert!(clip.selected(&slow).eq(clip.selected(&direct)));
        }
        assert_eq!(
            clip.selected(&Palette::SkipVoid(state(5)))
                .map(|(i, _, state)| (i, state.raw()))
                .collect::<Vec<_>>(),
            [(1, 0), (2, 8)]
        );
    }

    #[test]
    fn first_convex_copy_keeps_the_original_clipboard_plane_but_cut_protects_all_rows() {
        let mut selector = Selector::default();
        selector.switch(SelectionMode::Convex);
        for (i, p) in [
            Point::new(30, 159, 30),
            Point::new(33, 161, 30),
            Point::new(30, 159, 33),
            Point::new(31, 162, 32),
        ]
        .into_iter()
        .enumerate()
        {
            selector.set(i != 0, p).unwrap();
        }
        let first = selector.selection().unwrap();
        let clipboard = |selection: Selection| BlockArrayClipboard {
            occupants: Vec::new(),
            stored: Vec::new(),
            origin: Point::new(32, 160, 32),
            states: vec![state(1); 64],
            biomes: None,
            selection,
            entities: (0..64)
                .map(|i| (i, Arc::<[u8]>::from([10, 0, 0, 0])))
                .collect(),
        };
        let mut copied = clipboard(first.clone());
        let constraint = copied.selection.copy_constraint();
        assert_eq!(
            copied.copy_blocks(&Palette::Identity, state(0), constraint),
            5
        );
        assert_eq!(copied.entities.len(), 5);
        assert_eq!(copied.selected_states().count(), 10);
        assert_eq!(
            copied.selected_states().filter(|id| id.raw() != 0).count(),
            5
        );
        let mut next = clipboard(selector.selection().unwrap());
        let constraint = next.selection.copy_constraint();
        assert_eq!(
            next.copy_blocks(&Palette::Identity, state(0), constraint),
            10
        );
        let mut cut = clipboard(first);
        assert_eq!(cut.clear_unselected(&Palette::Identity, state(0)), 10);
        assert_eq!(cut.entities.len(), 10);
    }

    #[test]
    fn clipboard_distribution_ties_visit_whole_columns_first() {
        let mut selector = Selector::default();
        selector.switch(SelectionMode::Polygon { extend: false });
        selector.set(false, Point::ZERO).unwrap();
        selector.set(true, Point::new(2, 1, 0)).unwrap();
        selector.set(true, Point::SOUTH * 2).unwrap();
        let clip = BlockArrayClipboard {
            occupants: Vec::new(),
            stored: Vec::new(),
            selection: selector.selection().unwrap(),
            origin: Point::ZERO,
            states: (0..18).map(state).collect(),
            biomes: None,
            entities: BTreeMap::new(),
        };
        assert_eq!(
            clip.selected_states().map(StateId::raw).collect::<Vec<_>>(),
            [0, 9, 1, 10, 2, 11, 3, 12, 4, 13, 6, 15]
        );
    }

    #[test]
    fn shape_holes_are_omitted_on_paste_but_masked_voxels_inside_clear_the_target() {
        let mut selector = Selector::default();
        selector.switch(SelectionMode::Polygon { extend: false });
        selector.set(false, Point::ZERO).unwrap();
        selector.set(true, Point::EAST * 2).unwrap();
        selector.set(true, Point::SOUTH * 2).unwrap();
        let mut clip = BlockArrayClipboard {
            occupants: Vec::new(),
            stored: Vec::new(),
            selection: selector.selection().unwrap(),
            origin: Point::ZERO,
            states: vec![state(1); 9],
            biomes: None,
            entities: BTreeMap::from([(4, Arc::from([1u8])), (8, Arc::from([2u8]))]),
        };
        clip.states[4] = state(2);
        let filter = Palette::Remapped(HashMap::from([
            (state(1), Some(state(1))),
            (state(2), None),
        ]));
        assert_eq!(clip.clear_unselected(&filter, state(0)), 5);
        assert!(clip.entities.is_empty());
        assert_eq!(clip.states[8], state(0));
        assert_eq!(clip.selected_states().count(), 6);
        assert_eq!(clip.clear_unselected(&Palette::Identity, state(0)), 6);
        let paste = Palette::Remapped(HashMap::from([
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
    fn vertical_polygon_visits_keep_the_original_state_and_tag_indices() {
        let mut selector = Selector::default();
        selector.switch(SelectionMode::Polygon { extend: false });
        let origin = Point::new(-5, -8, -2);
        selector.set(false, origin).unwrap();
        selector
            .set(true, origin + Point::EAST * 2 + Point::UP)
            .unwrap();
        selector.set(true, origin + Point::SOUTH * 2).unwrap();
        let clip = BlockArrayClipboard {
            selection: selector.selection().unwrap(),
            origin,
            states: (0..18).map(state).collect(),
            entities: BTreeMap::from([(9, Arc::from([9u8]))]),
            biomes: None,
            occupants: Vec::new(),
            stored: Vec::new(),
        };
        let indices = clip
            .selected(&Palette::SkipVoid(state(1)))
            .map(|(i, p, id)| {
                assert_eq!(clip.selection.bounds.index(p), Some(i));
                assert_eq!(id.raw(), i as i32);
                if let Some(tag) = clip.entities.get(&i) {
                    assert_eq!(p, origin + Point::UP);
                    assert_eq!(tag.as_ref(), &[9]);
                }
                i
            })
            .collect::<Vec<_>>();
        assert_eq!(indices, [0, 9, 10, 2, 11, 3, 12, 4, 13, 6, 15]);
    }

    #[test]
    fn transformed_selector_adds_the_offset_before_flooring() {
        let min = Point::new(28, 159, 30);
        let max = Point::new(34, 162, 34);
        let clip = BlockArrayClipboard {
            selection: CuboidRegion::new(min, max).into(),
            origin: min + Point::new(1, 2, 1),
            states: vec![state(0); 140],
            entities: BTreeMap::new(),
            biomes: None,
            occupants: Vec::new(),
            stored: Vec::new(),
        };
        let rotation = Transform::default().rotate(45., 0., 0.);
        let to = Point::new(-29_999_994, 319, 29_999_994);
        assert_eq!(
            clip.transformed_region(to, rotation),
            CuboidRegion::new(
                Point::new(-29_999_994, 317, 29_999_992),
                Point::new(-29_999_993, 320, 29_999_999)
            )
        );
    }

    #[test]
    fn filtering_removes_omitted_tags_and_transform_uses_the_placement_origin() {
        let region = CuboidRegion::new(Point::new(30, 160, 30), Point::new(32, 160, 32));
        let origin = Point::new(32, 160, 32);
        let mut clip = BlockArrayClipboard {
            occupants: Vec::new(),
            stored: Vec::new(),
            selection: region.into(),
            origin,
            states: vec![state(1); 9],
            biomes: None,
            entities: BTreeMap::from([(4, Arc::<[u8]>::from([10, 0, 0, 0]))]),
        };
        clip.states[4] = state(2);
        let palette = Palette::Remapped(HashMap::from([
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
