// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Ordered WorldEdit positions for forward replay and reverse undo.

use super::BlockVector3;

#[derive(Debug, Clone)]
enum Storage {
    Packed(Vec<i64>),
    Coordinates {
        x: Vec<i32>,
        y: Vec<i32>,
        z: Vec<i32>,
    },
}

#[derive(Debug, Clone)]
pub struct PositionList(Storage);

impl PositionList {
    /// Eight bytes per position when coordinates fit WorldEdit's packed representation.
    pub const fn packed() -> Self {
        Self(Storage::Packed(Vec::new()))
    }

    /// One contiguous array per coordinate, including full-width vertical positions.
    pub const fn coordinates() -> Self {
        Self(Storage::Coordinates {
            x: Vec::new(),
            y: Vec::new(),
            z: Vec::new(),
        })
    }

    pub fn len(&self) -> usize {
        match &self.0 {
            Storage::Packed(values) => values.len(),
            Storage::Coordinates { x, .. } => x.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Heap storage reserved by the backing arrays, including unused capacity.
    pub fn allocated_bytes(&self) -> usize {
        match &self.0 {
            Storage::Packed(values) => values.capacity() * size_of::<i64>(),
            Storage::Coordinates { x, y, z } => {
                (x.capacity() + y.capacity() + z.capacity()) * size_of::<i32>()
            }
        }
    }

    /// Return the original position on packing failure. Never truncate a coordinate.
    pub fn push(&mut self, p: BlockVector3) -> Result<(), BlockVector3> {
        match &mut self.0 {
            Storage::Packed(values) => values.push(p.packed().ok_or(p)?),
            Storage::Coordinates { x, y, z } => {
                x.push(p.x);
                y.push(p.y);
                z.push(p.z);
            }
        }
        Ok(())
    }

    pub fn get(&self, index: usize) -> Option<BlockVector3> {
        match &self.0 {
            Storage::Packed(values) => values.get(index).copied().map(BlockVector3::from_packed),
            Storage::Coordinates { x, y, z } => {
                Some(BlockVector3::new(*x.get(index)?, y[index], z[index]))
            }
        }
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = BlockVector3> + ExactSizeIterator + '_ {
        (0..self.len()).map(|i| self.get(i).expect("index inside position list"))
    }

    pub fn clear(&mut self) {
        match &mut self.0 {
            Storage::Packed(values) => values.clear(),
            Storage::Coordinates { x, y, z } => {
                x.clear();
                y.clear();
                z.clear();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_modes_preserve_order_duplicates_and_bounds() {
        let input = [
            BlockVector3::new(-30_000_000, -2048, 30_000_000),
            BlockVector3::ZERO,
            BlockVector3::new(30_000_000, 2047, -30_000_000),
            BlockVector3::ZERO,
        ];
        for mut list in [PositionList::packed(), PositionList::coordinates()] {
            for point in input {
                list.push(point).unwrap();
            }
            assert!(list.iter().eq(input));
            assert!(list.iter().rev().eq(input.into_iter().rev()));
            assert_eq!(list.get(input.len()), None);
            let reserved = list.allocated_bytes();
            assert!(reserved >= input.len() * size_of::<i64>());
            list.clear();
            assert!(list.is_empty());
            assert_eq!(list.allocated_bytes(), reserved);
            assert_eq!(list.iter().next_back(), None);
        }
    }

    #[test]
    fn packing_failure_preserves_the_list_and_full_width_storage_accepts_the_point() {
        let mut packed = PositionList::packed();
        let mut full = PositionList::coordinates();
        for y in [i32::MIN, -2049, 2048, i32::MAX] {
            let point = BlockVector3::new(0, y, -1);
            assert_eq!(packed.push(point), Err(point));
            full.push(point).unwrap();
            assert_eq!(full.iter().next_back(), Some(point));
        }
        assert!(packed.is_empty());
    }
}
