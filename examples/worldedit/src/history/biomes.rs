// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! ChangeSetExtent captures the old biome even for a no-op. Keep each pair
//! of compact tables intact. The old and new slots refer to different keys.
use crate::{Error, Result};
use fabric::server::{
    biomes::{Biome, BiomeBatch, BiomeEdits},
    blocks::BlockPos,
    commands::Context,
};

#[derive(Debug)]
pub(super) struct BiomeChanges {
    before: BiomeBatch,
    after: BiomeEdits,
}

impl BiomeChanges {
    pub(super) fn len(&self) -> usize {
        self.after.len()
    }

    pub(super) fn rows(&self) -> impl Iterator<Item = (BlockPos, Option<&Biome>, &Biome)> {
        self.after
            .iter()
            .zip(self.before.iter())
            .map(|((at, key), old)| (at, old, key))
    }

    pub fn bytes(&self) -> usize {
        self.before.retained_bytes() + self.after.retained_bytes()
    }

    fn apply(source: &mut Context, edits: &BiomeEdits) -> Result<BiomeBatch> {
        source
            .apply_biomes(edits)?
            .ok_or_else(|| Error::message("A biome in this edit is no longer registered."))
    }

    pub fn write(source: &mut Context, edits: BiomeEdits) -> Result<Self> {
        let before = Self::apply(source, &edits)?;
        Ok(Self {
            before,
            after: edits,
        })
    }

    pub fn undo(&self, source: &mut Context) -> Result<()> {
        let edits = restore_rows(&self.after, self.before.iter())?;
        Self::apply(source, &edits)?;
        Ok(())
    }

    pub fn redo(&self, source: &mut Context) -> Result<()> {
        Self::apply(source, &self.after)?;
        Ok(())
    }
}

fn restore_rows<'a>(
    after: &BiomeEdits,
    before: impl ExactSizeIterator<Item = Option<&'a Biome>> + DoubleEndedIterator,
) -> Result<BiomeEdits> {
    let mut revert = BiomeEdits::with_capacity(after.len());
    for ((at, _), old) in after.iter().zip(before).rev() {
        if let Some(key) = old {
            revert.push(at, key)?;
        }
    }
    Ok(revert)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fabric::server::blocks::BlockPos;

    #[test]
    fn replay_skips_unavailable_cells_and_reverses_overlapping_biome_writes() {
        let at = BlockPos::new(1, 5, 4);
        let other = BlockPos::new(3, 6, 8);
        let a = Biome::from_key("test:a").unwrap();
        let b = Biome::from_key("test:b").unwrap();
        let mut edits = BiomeEdits::default();
        for (pos, key) in [(at, &b), (other, &a), (at, &a)] {
            edits.push(pos, key).unwrap();
        }
        let undo = restore_rows(&edits, [Some(&a), None, Some(&b)].into_iter()).unwrap();
        assert!(undo.iter().eq([(at, &b), (at, &a)]));
        assert!(undo.retained_bytes() >= 32);
    }
}
