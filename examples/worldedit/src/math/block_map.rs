// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Sparse block values grouped into 64 × 256 × 64 regions.
//!
//! As in WorldEdit's BlockMap, the inner key uses 20 bits. The outer origin
//! keeps every coordinate bit so even extended-height positions remain distinct.

use super::BlockVector3;
use std::collections::HashMap;

const XZ: i32 = 63;
const Y: i32 = 255;

fn split(p: BlockVector3) -> (BlockVector3, i32) {
    let origin = BlockVector3::new(p.x & !XZ, p.y & !Y, p.z & !XZ);
    let local = (p.x & XZ) | ((p.z & XZ) << 6) | ((p.y & Y) << 12);
    (origin, local)
}

fn point(origin: BlockVector3, local: i32) -> BlockVector3 {
    BlockVector3::new(
        origin.x | (local & XZ),
        origin.y | (local >> 12),
        origin.z | ((local >> 6) & XZ),
    )
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BlockMap<V> {
    groups: HashMap<BlockVector3, HashMap<i32, V>>,
    len: usize,
}

impl<V> Default for BlockMap<V> {
    fn default() -> Self {
        Self {
            groups: HashMap::new(),
            len: 0,
        }
    }
}

impl<V> BlockMap<V> {
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn clear(&mut self) {
        self.groups.clear();
        self.len = 0;
    }

    pub fn insert(&mut self, pos: BlockVector3, value: V) -> Option<V> {
        let (origin, local) = split(pos);
        let previous = self.groups.entry(origin).or_default().insert(local, value);
        if previous.is_none() {
            self.len += 1;
        }
        previous
    }

    pub fn get(&self, pos: BlockVector3) -> Option<&V> {
        let (origin, local) = split(pos);
        self.groups.get(&origin)?.get(&local)
    }

    pub fn contains_key(&self, pos: BlockVector3) -> bool {
        self.get(pos).is_some()
    }

    pub fn get_mut(&mut self, pos: BlockVector3) -> Option<&mut V> {
        let (origin, local) = split(pos);
        self.groups.get_mut(&origin)?.get_mut(&local)
    }

    pub fn remove(&mut self, pos: BlockVector3) -> Option<V> {
        let (origin, local) = split(pos);
        // Entry may reserve capacity even for a missing key.
        let group = self.groups.get_mut(&origin)?;
        let removed = group.remove(&local)?;
        if group.is_empty() {
            self.groups.remove(&origin);
        }
        self.len -= 1;
        Some(removed)
    }

    /// Iteration order is unspecified. Keep a separate position list for ordered history.
    pub fn iter(&self) -> impl Iterator<Item = (BlockVector3, &V)> {
        self.groups.iter().flat_map(|(&origin, group)| {
            group
                .iter()
                .map(move |(&local, value)| (point(origin, local), value))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grouped_coordinates_match_full_width_keys() {
        let coordinates = [
            i32::MIN,
            -30_000_000,
            -257,
            -256,
            -255,
            -65,
            -64,
            -63,
            -1,
            0,
            1,
            63,
            64,
            65,
            255,
            256,
            257,
            30_000_000,
            i32::MAX,
        ];
        let mut blocks = BlockMap::default();
        let mut reference = HashMap::new();
        for x in coordinates {
            for y in coordinates {
                for z in coordinates {
                    let p = BlockVector3::new(x, y, z);
                    let id = reference.len();
                    assert_eq!(blocks.insert(p, id), reference.insert(p, id));
                    assert_eq!(blocks.get(p), Some(&id));
                    assert!(blocks.contains_key(p));
                    assert_eq!(blocks.len(), reference.len());
                }
            }
        }
        assert_eq!(
            blocks
                .iter()
                .map(|(p, &v)| (p, v))
                .collect::<HashMap<_, _>>(),
            reference
        );
        for (p, id) in reference {
            assert_eq!(blocks.insert(p, id + 1), Some(id));
            *blocks.get_mut(p).unwrap() -= 1;
            assert_eq!(blocks.remove(p), Some(id));
            assert_eq!(blocks.remove(p), None);
        }
        assert!(blocks.is_empty());
        assert!(blocks.groups.is_empty());
    }

    #[test]
    fn empty_lookups_do_not_allocate_regions_or_require_a_default_value() {
        struct Value;
        let mut blocks = BlockMap::<Value>::default();
        assert!(blocks.get(BlockVector3::ZERO).is_none());
        assert!(blocks.remove(BlockVector3::ZERO).is_none());
        assert_eq!(blocks.groups.capacity(), 0);
        blocks.insert(BlockVector3::ZERO, Value);
        blocks.clear();
        assert!(blocks.is_empty());
        assert_eq!(blocks.iter().count(), 0);
    }
}
