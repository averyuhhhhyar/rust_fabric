// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! BlockArrayClipboard stores biomes in X, Z, Y order independently of block
//! states. Keep one compact palette over the whole selection. The same layout
//! can be shared with a schematic without resolving keys to world-specific IDs.
use crate::{Error, Result, regions::CuboidRegion};
use fabric::server::{biomes::Biome, commands::Context};
use std::collections::HashMap;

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

    pub fn iter(&self) -> impl ExactSizeIterator<Item = &Biome> {
        self.cells.iter().map(|&id| &self.palette[id as usize])
    }

    /// Clipboard cells that cut did not visit read as ocean.
    pub fn clear(&mut self, indices: impl Iterator<Item = usize>) {
        let mut indices = indices.peekable();
        if indices.peek().is_none() {
            return;
        }
        let ocean = self
            .palette
            .iter()
            .position(|key| key.key() == "minecraft:ocean")
            .unwrap_or_else(|| {
                self.palette
                    .push(Biome::from_key("minecraft:ocean").unwrap());
                self.palette.len() - 1
            });
        for index in indices {
            self.cells[index] = ocean as u32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
