//! Owned biome batches. Numeric slots belong to one batch. Keys are resolved
//! in the target level on every write so a reload cannot retarget an edit.
use super::{
    blocks::{BlockPos, MAX_BATCH, Volume},
    commands::{Context, invalid},
    transfers::{input, output},
};
use crate::Result;
use jni::{JValue, jni_sig, jni_str, objects::Auto};
use std::{collections::HashMap, sync::Arc};

/// A canonical registry key, independent of any session's numeric IDs.
/// Obtain keys from the current registry, a snapshot or a saved resource key.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Biome(Arc<str>);

impl Biome {
    pub fn key(&self) -> &str {
        &self.0
    }

    /// Restore a nonempty, fully qualified resource key. Syntax is checked
    /// here. Only the target server knows which data packs are loaded.
    pub fn from_key(key: &str) -> Option<Self> {
        let (namespace, path) = key.split_once(':')?;
        let valid =
            |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.');
        if namespace.is_empty()
            || namespace == ".."
            || path.is_empty()
            || !namespace.bytes().all(valid)
            || !path.bytes().all(|b| valid(b) || b == b'/')
        {
            return None;
        }
        Some(Self(Arc::from(key)))
    }

    fn parse(rows: &str) -> Result<Vec<Self>> {
        rows.lines()
            .map(|key| Self::from_key(key).ok_or_else(invalid))
            .collect()
    }
}

/// Read results use volume order. Write results use input order and include
/// duplicates. Out-of-world rows are None, including during writes.
#[derive(Clone, Debug, Default)]
pub struct BiomeBatch {
    palette: Vec<Biome>,
    slots: Vec<i32>,
}

impl BiomeBatch {
    fn decode(rows: &str, slots: Vec<i32>) -> Result<Self> {
        let palette = Biome::parse(rows)?;
        if slots
            .iter()
            .any(|&id| id != -1 && id as usize >= palette.len())
        {
            return Err(invalid());
        }
        Ok(Self { palette, slots })
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// Unique keys in order of first appearance in this batch.
    pub fn palette(&self) -> &[Biome] {
        &self.palette
    }

    pub fn get(&self, index: usize) -> Option<&Biome> {
        self.palette.get(*self.slots.get(index)? as usize)
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = Option<&Biome>> + DoubleEndedIterator {
        self.slots
            .iter()
            .map(|&slot| self.palette.get(slot as usize))
    }

    /// Expose compact slots for scans or worker tasks. -1 marks a missing
    /// value. Never combine slots from different batches without remapping.
    pub fn slots(&self) -> &[i32] {
        &self.slots
    }

    /// A capacity-based estimate. Charge the complete key text even if the
    /// underlying allocation is shared with another batch.
    pub fn retained_bytes(&self) -> usize {
        self.slots.capacity() * size_of::<i32>()
            + palette_bytes(&self.palette, self.palette.capacity())
    }
}

/// Ordered writes. Each row is four native-endian i32s, X, Y, Z and a slot
/// in the accompanying key table. No Java references or server IDs are held.
#[derive(Debug, Default)]
pub struct BiomeEdits {
    rows: Vec<[i32; 4]>,
    palette: Vec<Biome>,
    indices: HashMap<Biome, i32>,
}

impl BiomeEdits {
    pub fn with_capacity(count: usize) -> Self {
        Self {
            rows: Vec::with_capacity(count.min(MAX_BATCH)),
            ..Self::default()
        }
    }

    pub fn push(&mut self, at: BlockPos, biome: &Biome) -> Result<()> {
        if self.len() == MAX_BATCH {
            return Err(invalid());
        }
        let slot = if let Some(&[_, _, _, last]) = self.rows.last()
            && self.palette[last as usize] == *biome
        {
            last
        } else if let Some(&index) = self.indices.get(biome) {
            index
        } else {
            let index = self.palette.len() as i32;
            self.indices.insert(biome.clone(), index);
            self.palette.push(biome.clone());
            index
        };
        self.rows.push([at.x, at.y, at.z, slot]);
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn clear(&mut self) {
        self.rows.clear();
        self.indices.clear();
        self.palette.clear();
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = (BlockPos, &Biome)> + DoubleEndedIterator {
        self.rows
            .iter()
            .map(|&[x, y, z, id]| (BlockPos::new(x, y, z), &self.palette[id as usize]))
    }

    /// Capacity-based estimate for undo budgets. Shared key text is charged
    /// once per palette. Hash table control bytes and allocations are approximate.
    pub fn retained_bytes(&self) -> usize {
        self.rows.capacity() * size_of::<[i32; 4]>()
            + self.indices.capacity() * (size_of::<(Biome, i32)>() + 8)
            + palette_bytes(&self.palette, self.palette.capacity())
    }

    fn keys(&self) -> String {
        let mut rows = String::new();
        for biome in &self.palette {
            rows.push_str(biome.key());
            rows.push('\n');
        }
        rows
    }
}

fn palette_bytes(keys: &[Biome], capacity: usize) -> usize {
    capacity * size_of::<Biome>()
        + keys
            .iter()
            .map(|b| b.key().len() + 2 * size_of::<usize>())
            .sum::<usize>()
}

impl Context<'_, '_> {
    /// Enumerate this server's live biome registry, including data pack entries.
    pub fn biomes(&mut self) -> Result<Vec<Biome>> {
        if !fabric_bindings::SERVER_BIOMES {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.biomes]__");
        }
        let rows = self
            .env
            .call_method(
                self.raw,
                jni_str!("biomeKeys"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        Biome::parse(&self.string(rows)?)
    }

    /// Read at most MAX_BATCH cells, X fastest, then Z, then Y. Minecraft
    /// 26.4.1 stores the resolved biome at block resolution.
    pub fn snapshot_biomes(&mut self, region: Volume) -> Result<BiomeBatch> {
        if !fabric_bindings::SERVER_SNAPSHOT_BIOMES {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.snapshot_biomes]__");
        }
        let count = region
            .size()
            .filter(|&len| len <= MAX_BATCH)
            .ok_or_else(invalid)?;
        let mut slots = vec![-1; count];
        let [address, length] = output(&mut slots)?;
        let Volume { min, max } = region;
        let rows = self
            .env
            .call_method(
                self.raw,
                jni_str!("snapshotBiomes"),
                jni_sig!("(IIIIIIJI)Ljava/lang/String;"),
                &[
                    JValue::Int(min.x),
                    JValue::Int(min.y),
                    JValue::Int(min.z),
                    JValue::Int(max.x),
                    JValue::Int(max.y),
                    JValue::Int(max.z),
                    address,
                    length,
                ],
            )?
            .l()?;
        BiomeBatch::decode(&self.string(rows)?, slots)
    }

    /// Apply edits in order, notify watching clients and return the previous
    /// biome at each position. A missing registry key returns None before any
    /// write. Java exceptions may leave partial changes, as with block edits.
    pub fn apply_biomes(&mut self, edits: &BiomeEdits) -> Result<Option<BiomeBatch>> {
        if !fabric_bindings::SERVER_APPLY_BIOMES {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.apply_biomes]__");
        }
        if edits.is_empty() {
            return Ok(Some(BiomeBatch::default()));
        }
        let keys = Auto::new(self.env.new_string(edits.keys())?);
        let mut previous = vec![-1; edits.len()];
        let [records, words] = input(edits.rows.as_flattened())?;
        let [address, length] = output(&mut previous)?;
        let rows = self
            .env
            .call_method(
                self.raw,
                jni_str!("applyBiomes"),
                jni_sig!("(Ljava/lang/String;JIJI)Ljava/lang/String;"),
                &[JValue::Object(&keys), records, words, address, length],
            )?
            .l()?;
        if rows.is_null() {
            return Ok(None);
        }
        BiomeBatch::decode(&self.string(rows)?, previous).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_are_local_and_invalid_or_missing_rows_are_distinct() {
        let a = BiomeBatch::decode("test:a\ntest:b\n", vec![0, 1, -1, 0]).unwrap();
        let b = BiomeBatch::decode("test:b\ntest:a\n", vec![1, 0, -1, 1]).unwrap();
        assert!(a.iter().eq(b.iter()));
        assert_ne!(a.slots(), b.slots());
        assert_eq!(a.get(1).unwrap().key(), "test:b");
        assert!(a.get(2).is_none());
        assert!(a.get(4).is_none());
        assert!(BiomeBatch::decode("test:a\n", vec![1]).is_err());
        assert!(BiomeBatch::decode("", vec![-2]).is_err());
        assert!(Biome::from_key("custom-1.0:highland/dry_hills").is_some());
        assert!(Biome::from_key("custom:a\ncustom:b").is_none());
        for malformed in [
            "missing",
            "test:",
            "test:a\n\n",
            "missing:key:tail",
            ":path",
            "Test:path",
            "..:test",
            "a/b:x",
        ] {
            assert!(Biome::parse(malformed).is_err());
        }
    }

    #[test]
    fn repeated_edits_and_new_palettes_retain_input_order() {
        let keys = Biome::parse("minecraft:plains\ncustom:rain_forest\n").unwrap();
        let at = BlockPos::new(-17, 32, 7);
        let mut edits = BiomeEdits::with_capacity(4);
        for slot in [1, 0, 0, 1] {
            edits.push(at, &keys[slot]).unwrap();
        }
        assert_eq!(edits.keys(), "custom:rain_forest\nminecraft:plains\n");
        assert_eq!(
            edits.rows.as_flattened(),
            &[-17, 32, 7, 0, -17, 32, 7, 1, -17, 32, 7, 1, -17, 32, 7, 0]
        );
        assert!(edits.iter().eq([1, 0, 0, 1].map(|slot| (at, &keys[slot]))));
        edits.clear();
        edits.push(at, &keys[0]).unwrap();
        assert_eq!(edits.keys(), "minecraft:plains\n");
        assert_eq!(edits.rows[0][3], 0);
    }
}
