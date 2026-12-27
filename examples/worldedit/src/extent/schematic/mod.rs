// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Clipboard serialization is independent of the live block registry. Resolve
//! each palette entry once on the server thread before or after file I/O.
pub(crate) mod nbt;
pub(crate) mod snbt;
mod sponge;
pub(crate) mod storage;

use super::biomes::BiomeVolume;
use super::clipboard::{BlockArrayClipboard, ClipboardHolder, Filter, Palette};
use super::entities::Stored;
use crate::{
    Error, Result,
    function::BlockCatalog,
    math::{BlockVector3 as Point, transform::Transform},
    regions::CuboidRegion,
};
use fabric::server::{blocks::StateId, commands::Context};
use std::{
    collections::{BTreeMap, HashMap, hash_map::Entry},
    sync::Arc,
};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum Sponge {
    V2 = 2,
    V3 = 3,
}

struct Schematic {
    region: CuboidRegion,
    origin: Point,
    palette: Vec<String>,
    cells: Vec<u32>,
    biomes: Option<Arc<BiomeVolume>>,
    entities: BTreeMap<usize, Arc<[u8]>>,
    occupants: Vec<Stored>,
}

impl Schematic {
    fn capture(
        data: &BlockArrayClipboard,
        mut name: impl FnMut(StateId) -> Result<String>,
    ) -> Result<Self> {
        let mut lookup = HashMap::new();
        let mut palette = Vec::new();
        let mut cells = Vec::with_capacity(data.states.len());
        for &state in &data.states {
            let id = match lookup.entry(state) {
                Entry::Occupied(e) => *e.get(),
                Entry::Vacant(e) => {
                    let id = palette.len() as u32;
                    palette.push(name(state)?);
                    e.insert(id);
                    id
                }
            };
            cells.push(id);
        }
        Ok(Self {
            region: data.selection.bounds,
            origin: data.origin,
            palette,
            cells,
            biomes: data.biomes.clone(),
            entities: data.entities.clone(),
            occupants: Stored::from_clipboard(
                &data.stored,
                &data.occupants,
                data.origin,
                Transform::default(),
            )?,
        })
    }

    /// Legacy WE files keep tile data even when the game now stores
    /// everything in the state. Keep an archive for file roundtrips.
    /// The world, patterns and brushes see only modern entity payloads.
    fn holder(mut self, resolve: impl FnMut(&str) -> Result<StateId>) -> Result<ClipboardHolder> {
        use fastnbt::Value;
        let mut archive = BTreeMap::new();
        for (i, raw) in std::mem::take(&mut self.entities) {
            let mut tag: HashMap<String, Value> = nbt::read(&raw)?;
            let name = &self.palette[self.cells[i] as usize];
            let block = name.split('[').next().unwrap_or_default();
            let id = tag.get("id").and_then(Value::as_str).unwrap_or_default();
            let archived = matches!(id, "minecraft:bed" | "bed")
                && block.starts_with("minecraft:")
                && block.ends_with("_bed")
                || matches!(id, "minecraft:note_block" | "note_block")
                    && block == "minecraft:note_block";
            if archived {
                archive.insert(i, raw);
                continue;
            }
            let mut local = false;
            for name in ["x", "y", "z"] {
                local |= tag.remove(name).is_some();
            }
            if local {
                archive.insert(i, raw);
                let stripped = fastnbt::to_bytes(&tag).map_err(|_| nbt::invalid())?;
                self.entities.insert(i, stripped.into());
            } else {
                self.entities.insert(i, raw);
            }
        }
        let mut holder = ClipboardHolder::from(self.clipboard(resolve)?);
        holder.archive = Arc::new(archive);
        Ok(holder)
    }

    fn clipboard(
        self,
        mut resolve: impl FnMut(&str) -> Result<StateId>,
    ) -> Result<BlockArrayClipboard> {
        let ids: Vec<_> = self
            .palette
            .iter()
            .map(|name| resolve(name))
            .collect::<Result<_>>()?;
        // The reader validates every index against the dense palette.
        let states = self
            .cells
            .into_iter()
            .map(|idx| ids[idx as usize])
            .collect();
        Ok(BlockArrayClipboard {
            occupants: Vec::new(),
            stored: self.occupants,
            biomes: self.biomes,
            selection: self.region.into(),
            origin: self.origin,
            states,
            entities: self.entities,
        })
    }
}

/// ClipboardTransformBaker encloses all eight corners when saving a
/// rotated schematic. The two selection endpoints used by //paste -s
/// are insufficient for angles between quarter turns.
fn baked_region(region: CuboidRegion, origin: Point, transform: Transform) -> Result<CuboidRegion> {
    let (lo, hi) = (region.min(), region.max());
    let base = [origin.x, origin.y, origin.z].map(f64::from);
    let mut min = [i32::MAX; 3];
    let mut max = [i32::MIN; 3];
    for x in [lo.x, hi.x] {
        for y in [lo.y, hi.y] {
            for z in [lo.z, hi.z] {
                let point = [x, y, z];
                let delta = std::array::from_fn(|i| f64::from(point[i]) - base[i]);
                let moved = transform.vector(delta);
                for i in 0..3 {
                    let coord = moved[i] + base[i];
                    if !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&coord) {
                        return Err(Error::message("Invalid transformed clipboard bounds."));
                    }
                    min[i] = min[i].min(coord.floor() as i32);
                    max[i] = max[i].max(coord.ceil() as i32);
                }
            }
        }
    }
    Ok(CuboidRegion::new(
        Point::new(min[0], min[1], min[2]),
        Point::new(max[0], max[1], max[2]),
    ))
}

impl ClipboardHolder {
    fn export(
        &self,
        data: &BlockArrayClipboard,
        name: impl FnMut(StateId) -> Result<String>,
    ) -> Result<Schematic> {
        let mut contents = Schematic::capture(data, name)?;
        if self.transform == Transform::default() {
            contents
                .entities
                .extend(self.archive.iter().map(|(&k, v)| (k, Arc::clone(v))));
        }
        Ok(contents)
    }

    /// Bake a transformed view into a fresh clipboard for export. The actor's
    /// clipboard remains unchanged, including its lazy transform.
    fn baked(
        &self,
        source: &mut Context,
        blocks: &mut BlockCatalog,
    ) -> Result<Arc<BlockArrayClipboard>> {
        if self.transform == Transform::default() {
            return Ok(Arc::clone(&self.data));
        }
        let origin = self.data.origin;
        let region = baked_region(self.data.selection.bounds, origin, self.transform)?;
        let air = blocks.state(source, "minecraft:air", "<pattern>")?;
        let len = region.checked_len()?;
        let palette = self
            .data
            .palette(source, blocks, self.transform, Filter::default())?;
        self.bake_cells(region, vec![air; len], &palette)
    }

    fn bake_cells(
        &self,
        region: CuboidRegion,
        mut states: Vec<StateId>,
        palette: &Palette,
    ) -> Result<Arc<BlockArrayClipboard>> {
        let origin = self.data.origin;
        let mut biomes = self
            .data
            .biomes
            .as_ref()
            .map(|data| data.blank_like(states.len()));
        let mut entities = BTreeMap::new();
        for (index, p, state) in self.data.selected(palette) {
            let to = origin + self.transform.point(p - origin, 0.);
            // ExtentBlockCopy floors the transformed offset before
            // adding the origin, unlike ClipboardTransformBaker. A point
            // can miss the rounded edge due to floating-point cancellation.
            let Some(dest) = region.index(to) else {
                continue;
            };
            states[dest] = state;
            if let (Some(input), Some(output)) = (&self.data.biomes, &mut biomes) {
                output.cells[dest] = input.cells[index];
            }
            if let Some(tag) = self
                .archive
                .get(&index)
                .or_else(|| self.data.entities.get(&index))
            {
                entities.insert(dest, Arc::clone(tag));
            } else {
                // Several source cells may round to the same destination.
                // A later ordinary block replaces the entire prior state.
                entities.remove(&dest);
            }
        }
        Ok(Arc::new(BlockArrayClipboard {
            occupants: Vec::new(),
            stored: Stored::from_clipboard(
                &self.data.stored,
                &self.data.occupants,
                origin,
                self.transform,
            )?,
            biomes: biomes.map(Arc::new),
            selection: region.into(),
            origin,
            states,
            entities,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fastnbt::Value;

    #[test]
    fn collisions_keep_only_the_last_cells_tag() {
        let transform = Transform::default().rotate(45., 0., 0.);
        let bounds = CuboidRegion::new(Point::ZERO, Point::EAST);
        let target = baked_region(bounds, Point::ZERO, transform).unwrap();
        for last in [false, true] {
            let state = |i| StateId::from_raw(i).unwrap();
            let mut clip = BlockArrayClipboard {
                selection: bounds.into(),
                origin: Point::ZERO,
                states: vec![state(1), state(2)],
                biomes: None,
                stored: Vec::new(),
                occupants: Vec::new(),
                entities: BTreeMap::from([(0, Arc::from([1u8]))]),
            };
            if last {
                clip.entities.insert(1, Arc::from([2u8]));
            }
            let holder = ClipboardHolder {
                data: Arc::new(clip),
                transform,
                archive: Default::default(),
            };
            let baked = holder
                .bake_cells(
                    target,
                    vec![state(0); target.checked_len().unwrap()],
                    &Palette::Identity,
                )
                .unwrap();
            let index = target.index(Point::ZERO).unwrap();
            assert_eq!(baked.states[index], state(2));
            assert_eq!(
                baked.entities.get(&index).map(|tag| tag[0]),
                last.then_some(2)
            );
        }
    }

    #[test]
    fn oblique_saves_enclose_every_corner_and_expand_fractional_edges() {
        let origin = Point::new(-8, 60, -7);
        let input = CuboidRegion::new(origin, origin + Point::new(2, 0, 2));
        let turn = Transform::default().rotate(45., 0., 0.);
        let result = baked_region(input, origin, turn).unwrap();
        assert_eq!(
            result,
            CuboidRegion::new(Point::new(-10, 60, -7), Point::new(-6, 60, -4))
        );
        for angle in [[45., 0., 0.], [30., 45., 15.], [0., 0., 90.]] {
            let [y, x, z] = angle;
            let t = Transform::default().rotate(y, x, z);
            let source =
                CuboidRegion::new(origin - Point::new(2, 3, 1), origin + Point::new(4, 5, 6));
            let out = baked_region(source, origin, t).unwrap();
            for pos in source.points() {
                assert!(out.contains(origin + t.point(pos - origin, 0.)));
            }
        }
        assert!(
            baked_region(input, origin, Transform::default().rotate(f64::NAN, 0., 0.)).is_err()
        );
        let far = Point::new(i32::MAX, 0, 0);
        assert!(
            baked_region(
                CuboidRegion::new(far - Point::EAST, far),
                far,
                Transform::default().flip(Point::EAST)
            )
            .is_err()
        );
    }

    #[test]
    fn sponge_round_trip_preserves_origin_negative_offset_palette_and_container() {
        let state = |n| StateId::from_raw(n).unwrap();
        let raw = HashMap::from([
            ("id".to_owned(), Value::String("minecraft:chest".into())),
            (
                "Items".to_owned(),
                Value::List(vec![Value::Compound(HashMap::from([
                    ("Slot".to_owned(), Value::Byte(3)),
                    ("count".to_owned(), Value::Int(7)),
                    ("id".to_owned(), Value::String("minecraft:diamond".into())),
                ]))]),
            ),
        ]);
        let data = BlockArrayClipboard {
            occupants: Vec::new(),
            stored: vec![Stored::new(
                [-3.25, 65.25, 22.50],
                [90., -35.],
                fastnbt::to_bytes(&HashMap::from([(
                    "id",
                    Value::String("minecraft:marker".into()),
                )]))
                .unwrap()
                .into(),
            )],
            biomes: Some(Arc::new(BiomeVolume {
                palette: ["custom:desert", "minecraft:desert"]
                    .map(|name| fabric::server::biomes::Biome::from_key(name).unwrap())
                    .into(),
                cells: vec![1, 1, 0, 1, 0, 1, 0, 0],
            })),
            selection: CuboidRegion::new(Point::new(-4, 64, 22), Point::new(-3, 65, 23)).into(),
            origin: Point::new(1, 62, 22),
            states: [3, 1, 1, 2, 1, 1, 3, 2].map(state).into(),
            entities: BTreeMap::from([(6, Arc::from(fastnbt::to_bytes(&raw).unwrap()))]),
        };
        let names = [
            "unused",
            "minecraft:air",
            "minecraft:oak_log[axis=z]",
            "minecraft:chest",
        ];
        let s = Schematic::capture(&data, |id| Ok(names[id.raw() as usize].into())).unwrap();
        assert_eq!(s.palette.len(), 3);
        let mut bytes = Vec::new();
        sponge::write(&s, Sponge::V3, &mut bytes).unwrap();
        let result = sponge::read(bytes.as_slice())
            .unwrap()
            .clipboard(|name| Ok(state(names.iter().position(|s| *s == name).unwrap() as i32)))
            .unwrap();
        assert_eq!(result.states, data.states);
        assert!(result.occupants.is_empty());
        assert_eq!(result.stored.len(), 1);
        let (pos, angle, record) = result.stored[0].raw();
        assert_eq!(pos, [-3.25, 65.25, 22.50]);
        assert_eq!(angle, [90., -35.]);
        let saved: HashMap<String, Value> = nbt::read(record).unwrap();
        assert_eq!(saved["id"].as_str(), Some("minecraft:marker"));
        assert_eq!(result.biomes, data.biomes);
        assert_eq!(result.origin, data.origin);
        assert_eq!(result.selection.bounds, data.selection.bounds);
        assert_eq!(
            nbt::read::<HashMap<String, Value>>(&result.entities[&6]).unwrap(),
            raw
        );
        assert!(sponge::read(&bytes[..bytes.len() - 2]).is_err());
    }

    #[test]
    #[ignore = "Set WORLDEDIT_STOCK_SCHEMATICS to a directory saved by the reference server"]
    fn load_real_worldedit_schematic_fixtures() {
        let root =
            std::path::PathBuf::from(std::env::var_os("WORLDEDIT_STOCK_SCHEMATICS").unwrap());
        let read = |file| sponge::read(std::fs::File::open(root.join(file)).unwrap()).unwrap();
        let fixture = read("rf_fixture.schem");
        assert_eq!(fixture.origin, Point::new(32, 160, 32));
        assert_eq!(fixture.region.min(), Point::new(30, 160, 30));
        assert_eq!(fixture.cells.len(), 75);
        assert_eq!(
            fixture
                .cells
                .iter()
                .filter(|&&id| fixture.palette[id as usize] == "minecraft:glass")
                .count(),
            // Walls report 60 placements, including shared corners.
            48
        );
        let sample = read("rf_biomes.schem");
        assert_eq!(sample.region.size(), Point::new(8, 4, 8));
        let volume = sample.biomes.unwrap();
        assert_eq!(volume.cells.len(), 256);
        for (index, biome) in volume.iter().enumerate() {
            let expected = match (index % 8, index / 8 % 8) {
                (0..4, 0..4) => "minecraft:desert",
                (4..8, 4..8) => "minecraft:badlands",
                _ => "minecraft:plains",
            };
            assert_eq!(biome.key(), expected, "cell {index}");
        }
        let chest = read("rf_container.schem");
        let raw: HashMap<String, Value> = nbt::read(&chest.entities[&0]).unwrap();
        let Value::List(items) = &raw["Items"] else {
            panic!("Expected a chest item list")
        };
        assert_eq!(items.len(), 2);
        for (item, slot, count) in [(&items[0], 0, 4), (&items[1], 11, 17)] {
            let Value::Compound(data) = item else {
                panic!("Expected item compound")
            };
            assert_eq!(data["Slot"].as_i64(), Some(slot));
            assert_eq!(data["count"].as_i64(), Some(count));
        }
    }
}

#[cfg(test)]
mod archive_tests {
    use super::*;
    use fastnbt::Value;
    #[test]
    fn obsolete_tile_data_is_archived_but_never_sent_to_live_blocks() {
        let names = [
            "minecraft:blue_bed[part=head]",
            "minecraft:note_block[note=2]",
            "minecraft:chest",
            "minecraft:stone",
        ];
        let tags = [
            "minecraft:bed",
            "note_block",
            "minecraft:chest",
            "minecraft:bed",
        ];
        let entities: BTreeMap<usize, Arc<[u8]>> = tags
            .iter()
            .enumerate()
            .map(|(i, &id)| {
                let fields = HashMap::from([
                    ("id", Value::String(id.into())),
                    ("x", Value::Int(i as i32)),
                ]);
                (i, fastnbt::to_bytes(&fields).unwrap().into())
            })
            .collect();
        let sample = Schematic {
            region: CuboidRegion::new(Point::ZERO, Point::new(3, 0, 0)),
            origin: Point::ZERO,
            palette: names.map(str::to_owned).to_vec(),
            cells: vec![0, 1, 2, 3],
            biomes: None,
            entities: entities.clone(),
            occupants: Vec::new(),
        };
        let holder = sample
            .holder(|name| {
                Ok(
                    StateId::from_raw(names.iter().position(|&n| n == name).unwrap() as i32)
                        .unwrap(),
                )
            })
            .unwrap();
        // An invalid bed tag on stone must still fail the engine's normal check.
        assert_eq!(
            holder.data.entities.keys().copied().collect::<Vec<_>>(),
            [2, 3]
        );
        let chest: HashMap<String, Value> = nbt::read(&holder.data.entities[&2]).unwrap();
        assert!(!chest.contains_key("x"));
        let saved = holder
            .export(&holder.data, |id| Ok(names[id.raw() as usize].into()))
            .unwrap();
        assert_eq!(saved.entities, entities);
    }
}
