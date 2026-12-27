// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! BlockArrayClipboard stores biomes in X, Z, Y order independently of block
//! states. Keep one compact palette over the whole selection. The same layout
//! can be shared with a schematic without resolving keys to world-specific IDs.
use crate::{Error, Result, regions::CuboidRegion};
use fabric::server::{biomes::Biome, commands::Context};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BiomeVolume {
    pub palette: Vec<Biome>,
    pub cells: Vec<u32>,
}

impl BiomeVolume {
    pub fn capture(source: &mut Context, region: CuboidRegion) -> Result<Self> {
        let mut cells = Vec::with_capacity(region.checked_len()?);
        let mut palette = Vec::new();
        let mut indices = HashMap::new();
        for tile in region.tiles() {
            let batch = source.snapshot_biomes(tile)?;
            let translated: Vec<u32> = batch
                .palette()
                .iter()
                .map(|key| {
                    *indices.entry(key.clone()).or_insert_with(|| {
                        palette.push(key.clone());
                        (palette.len() - 1) as u32
                    })
                })
                .collect();
            for &slot in batch.slots() {
                let id = translated
                    .get(slot as usize)
                    .ok_or_else(|| Error::message("Outside the world."))?;
                cells.push(*id);
            }
        }
        Ok(Self { palette, cells })
    }

    /// Fill holes in a rotated clipboard with the BlockArrayClipboard
    /// default. Local palette indices retain their source meaning.
    pub fn blank_like(&self, count: usize) -> Self {
        let mut data = Self {
            palette: self.palette.clone(),
            cells: vec![],
        };
        let ocean = data.ocean();
        data.cells = vec![ocean; count];
        data
    }

    /// Missing data packs leave nulls in WorldEdit's biome array. Readers
    /// then observe ocean. Remap missing slots once, preserving distinct
    /// custom keys that still exist and a dense palette on the next save.
    pub fn resolve(&mut self, known: &[Biome]) {
        let keys: HashSet<_> = known.iter().collect();
        if self.palette.iter().all(|key| keys.contains(key)) {
            return;
        }
        let mut indices = HashMap::new();
        let ocean = Biome::from_key("minecraft:ocean").unwrap();
        let mut palette = Vec::new();
        let slots: Vec<_> = self
            .palette
            .iter()
            .map(|key| {
                let found = if keys.contains(key) { key } else { &ocean };
                *indices.entry(found).or_insert_with(|| {
                    palette.push(found.clone());
                    (palette.len() - 1) as u32
                })
            })
            .collect();
        for cell in &mut self.cells {
            *cell = slots[*cell as usize];
        }
        self.palette = palette;
    }

    #[cfg(test)]
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &Biome> {
        self.cells.iter().map(|&id| &self.palette[id as usize])
    }

    /// Clipboard cells that cut did not visit read as ocean.
    pub fn clear(&mut self, indices: impl Iterator<Item = usize>) {
        let mut indices = indices.peekable();
        if indices.peek().is_none() {
            return;
        }
        let ocean = self.ocean();
        for index in indices {
            self.cells[index] = ocean;
        }
    }

    fn ocean(&mut self) -> u32 {
        self.palette
            .iter()
            .position(|key| key.key() == "minecraft:ocean")
            .unwrap_or_else(|| {
                self.palette
                    .push(Biome::from_key("minecraft:ocean").unwrap());
                self.palette.len() - 1
            }) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_registry_entries_do_not_leave_duplicate_palette_keys() {
        let mut volume = BiomeVolume {
            palette: [
                "removed:test",
                "minecraft:ocean",
                "custom:kept",
                "removed:second",
            ]
            .map(|name| Biome::from_key(name).unwrap())
            .into(),
            cells: vec![0, 1, 2, 3, 2],
        };
        let known = volume.palette[1..3].to_vec();
        volume.resolve(&known);
        assert_eq!(volume.palette, known);
        assert_eq!(volume.cells, [0, 0, 1, 0, 1]);
        assert_eq!(volume.blank_like(3).cells, [0; 3]);
    }

    #[test]
    fn ocean_fallback_for_skipped_clipboard_cells_is_lazy() {
        let mut data = BiomeVolume {
            palette: vec![Biome::from_key("minecraft:desert").unwrap()],
            cells: vec![0; 5],
        };
        data.clear(std::iter::empty());
        assert_eq!(data.palette.len(), 1);
        data.clear([0, 4].into_iter());
        data.clear([2].into_iter());
        assert_eq!(data.cells, [1, 0, 1, 0, 1]);
        assert_eq!(data.palette.len(), 2);
        assert_eq!(data.iter().next().unwrap().key(), "minecraft:ocean");
    }
}
