// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Clipboard serialization is independent of the live block registry. Resolve
//! each palette entry once on the server thread before or after file I/O.
pub(crate) mod nbt;
pub(crate) mod snbt;
mod sponge;
pub(crate) mod storage;

use super::biomes::BiomeVolume;
use super::clipboard::{BlockArrayClipboard, ClipboardHolder, Filter};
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

impl ClipboardHolder {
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
        let region = self.data.transformed_region(origin, self.transform);
        let air = blocks.state(source, "minecraft:air", "<pattern>")?;
        let mut states = vec![air; region.checked_len()?];
        let mut biomes = self
            .data
            .biomes
            .as_ref()
            .map(|data| data.blank_like(states.len()));
        let mut entities = BTreeMap::new();
        let palette = self
            .data
            .palette(source, blocks, self.transform, Filter::default())?;
        for (index, p, state) in self.data.selected(&palette) {
            let to = origin + self.transform.point(p - origin, 0.);
            let dest = region
                .index(to)
                .ok_or_else(|| Error::message("Invalid transformed clipboard bounds."))?;
            states[dest] = state;
            if let (Some(input), Some(output)) = (&self.data.biomes, &mut biomes) {
                output.cells[dest] = input.cells[index];
            }
            if let Some(tag) = self.data.entities.get(&index) {
                entities.insert(dest, Arc::clone(tag));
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
        sponge::write(&s, &mut bytes).unwrap();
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
