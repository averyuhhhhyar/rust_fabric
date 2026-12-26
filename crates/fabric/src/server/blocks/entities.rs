//! Sparse, position-independent block-entity payloads. The key is a row in
//! the associated state snapshot or ordered edit list, never a Java pointer.
use super::{Context, Edits, MAX_BATCH, Volume, invalid};
use crate::Result;
use jni::{
    JValue, jni_sig, jni_str,
    objects::{Auto, JByteArray, JIntArray, JObject},
};
use std::{collections::BTreeMap, sync::Arc};

/// Maximum bytes per transfer, including the eight-byte framing per payload.
pub const MAX_ENTITY_BYTES: usize = 32 * 1024 * 1024;

/// Each row contains an uncompressed, big-endian NBT compound with its
/// Minecraft block-entity ID. Coordinates are supplied by the target edit.
/// Cloning one payload only increments its reference count.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BlockEntities {
    entries: BTreeMap<usize, Arc<[u8]>>,
    bytes: usize,
}

impl BlockEntities {
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    pub fn encoded_len(&self) -> usize {
        self.bytes
    }
    pub fn get(&self, index: usize) -> Option<&Arc<[u8]>> {
        self.entries.get(&index)
    }
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (usize, &Arc<[u8]>)> {
        self.entries.iter().map(|(&row, data)| (row, data))
    }
    pub fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
    }
    /// Associate a payload with exactly one row. Reject duplicate rows,
    /// missing TAG_Compound roots and oversized transfers before entering Java.
    pub fn insert(&mut self, index: usize, data: Arc<[u8]>) -> Result<()> {
        if index >= MAX_BATCH
            || data.len() < 4
            || data[0] != 10
            || data.len() > MAX_ENTITY_BYTES.saturating_sub(self.bytes + 8)
            || self.entries.contains_key(&index)
        {
            return Err(invalid());
        }
        self.bytes += data.len() + 8;
        self.entries.insert(index, data);
        Ok(())
    }

    fn encode(&self, start: usize, rows: usize) -> Result<Vec<u8>> {
        if self
            .entries
            .last_key_value()
            .is_some_and(|(&i, _)| i >= rows)
        {
            return Err(invalid());
        }
        let mut out = Vec::with_capacity(self.bytes);
        for (&index, data) in self.entries.range(start..) {
            out.extend_from_slice(&((index - start) as u32).to_be_bytes());
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            out.extend_from_slice(data);
        }
        Ok(out)
    }

    fn decode(mut input: &[u8], rows: usize) -> Result<Self> {
        if input.len() > MAX_ENTITY_BYTES {
            return Err(invalid());
        }
        let mut entities = Self::default();
        while !input.is_empty() {
            let (row, rest) = input.split_first_chunk().ok_or_else(invalid)?;
            let (length, rest) = rest.split_first_chunk().ok_or_else(invalid)?;
            let index = u32::from_be_bytes(*row) as usize;
            let size = u32::from_be_bytes(*length) as usize;
            if index >= rows || size > rest.len() {
                return Err(invalid());
            }
            let (data, rest) = rest.split_at(size);
            entities.insert(index, Arc::from(data))?;
            input = rest;
        }
        Ok(entities)
    }
}

/// A snapshot or the previous contents of changed positions. Negative IDs
/// have the same meaning as in Context::snapshot and Context::apply.
#[derive(Debug, Default)]
#[must_use = "check next_row and retain the completed prefix for undo"]
pub struct BlockBatch {
    pub states: Vec<i32>,
    pub entities: BlockEntities,
    /// An output-budget stop occurred immediately before this original edit
    /// row. All preceding rows completed. Snapshots always return None.
    pub next_row: Option<usize>,
}

fn retain() -> Result<()> {
    if fabric_bindings::SERVER_ENTITIES {
        Ok(())
    } else {
        fabric_bindings::omitted("__rustfabric_use_v2[server.block_entities]__")
    }
}

impl<'local> Context<'_, 'local> {
    fn entity_batch(
        &mut self,
        obj: JObject<'local>,
        count: usize,
        start: Option<usize>,
    ) -> Result<BlockBatch> {
        let mut states = self.read_ids(obj, count + 1 + usize::from(start.is_some()))?;
        let size = usize::try_from(states.pop().ok_or_else(invalid)?).map_err(|_| invalid())?;
        let mut next_row = None;
        if let Some(start) = start {
            let done = usize::try_from(states.pop().ok_or_else(invalid)?).map_err(|_| invalid())?;
            if done > count {
                return Err(invalid());
            }
            if done < count {
                next_row = Some(start + done);
                states.truncate(done);
            }
        }
        let entities = if size == 0 {
            BlockEntities::default()
        } else {
            if size > MAX_ENTITY_BYTES {
                return Err(invalid());
            }
            let obj = self
                .env
                .call_method(self.raw, jni_str!("takeEntities"), jni_sig!("()[B"), &[])?
                .l()?;
            let array = Auto::new(self.env.cast_local::<JByteArray>(obj)?);
            if array.len(self.env)? != size {
                return Err(invalid());
            }
            BlockEntities::decode(&self.env.convert_byte_array(&*array)?, states.len())?
        };
        Ok(BlockBatch {
            states,
            entities,
            next_row,
        })
    }

    /// Read sparse XYZ points and block-entity tags in the supplied order.
    /// Repeated points occupy independent rows. Out-of-world points return
    /// -1 without a tag. Inputs are borrowed only for this synchronous call.
    ///
    /// At most [`MAX_BATCH`] points and [`MAX_ENTITY_BYTES`] encoded tag bytes
    /// fit in one snapshot. If either limit is exceeded, no prefix is returned.
    pub fn snapshot_points_with_entities(&mut self, points: &[[i32; 3]]) -> Result<BlockBatch> {
        if !fabric_bindings::SERVER_SNAPSHOT_POINTS_WITH_ENTITIES {
            return fabric_bindings::omitted(
                "__rustfabric_use_v2[server.snapshot_points_with_entities]__",
            );
        }
        if points.len() > MAX_BATCH {
            return Err(invalid());
        }
        if points.is_empty() {
            return Ok(BlockBatch::default());
        }
        let args = crate::server::transfers::input(points.as_flattened())?;
        let obj = self
            .env
            .call_method(
                self.raw,
                jni_str!("snapshotPointsWithEntities"),
                jni_sig!("(JI)[I"),
                &args,
            )?
            .l()?;
        self.entity_batch(obj, points.len(), None)
    }

    /// Read state IDs and any matching block entities in X/Z/Y order. Plain
    /// blocks produce no NBT buffer or additional Java call.
    pub fn snapshot_with_entities(&mut self, region: Volume) -> Result<BlockBatch> {
        retain()?;
        let count = region
            .size()
            .filter(|&n| n <= MAX_BATCH)
            .ok_or_else(invalid)?;
        let Volume { min, max } = region;
        let args = [min.x, min.y, min.z, max.x, max.y, max.z].map(JValue::Int);
        let obj = self
            .env
            .call_method(
                self.raw,
                jni_str!("snapshotWithEntities"),
                jni_sig!("(IIIIII)[I"),
                &args,
            )?
            .l()?;
        self.entity_batch(obj, count, None)
    }

    /// Apply ordered edits while preserving block-entity data for undo.
    /// Supplied tags are decoded and checked against target states before
    /// writes. Replaced containers do not drop their inventory on the ground.
    /// A server exception during writes can still leave a partial batch.
    pub fn apply_with_entities(
        &mut self,
        edits: &Edits,
        entities: &BlockEntities,
    ) -> Result<BlockBatch> {
        self.apply_entity_window(edits, entities, 0, MAX_ENTITY_BYTES)
    }

    /// Apply rows starting at `start`, stopping before the first edit whose
    /// previous tag would exceed `budget` bytes. Returned states and tags are
    /// relative to `start`. Resume at the absolute `next_row` with a fresh
    /// budget. If `next_row == Some(start)`, a single tag exceeded the budget.
    pub fn apply_entity_window(
        &mut self,
        edits: &Edits,
        entities: &BlockEntities,
        start: usize,
        budget: usize,
    ) -> Result<BlockBatch> {
        retain()?;
        if edits.len() > MAX_BATCH || start > edits.len() || budget > MAX_ENTITY_BYTES {
            return Err(invalid());
        }
        let bytes = entities.encode(start, edits.len())?;
        if edits.len() == start {
            return Ok(BlockBatch::default());
        }
        let window = &edits.words[start * 4..];
        let words = Auto::new(JIntArray::new(self.env, window.len())?);
        words.set_region(self.env, 0, window)?;
        let data = Auto::new(if bytes.is_empty() {
            JByteArray::null()
        } else {
            self.env.byte_array_from_slice(&bytes)?
        });
        let obj = self
            .env
            .call_method(
                self.raw,
                jni_str!("applyWithEntities"),
                jni_sig!("([I[BI)[I"),
                &[
                    JValue::Object(&words),
                    JValue::Object(&data),
                    JValue::Int(budget as i32),
                ],
            )?
            .l()?;
        self.entity_batch(obj, edits.len() - start, Some(start))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Arc<[u8]> {
        Arc::from([10, 0, 0, 0])
    }

    #[test]
    fn sparse_rows_round_trip_and_validate_against_the_associated_batch() {
        let mut data = BlockEntities::default();
        data.insert(7, sample()).unwrap();
        data.insert(1, sample()).unwrap();
        assert!(data.insert(1, sample()).is_err());
        assert!(data.insert(MAX_BATCH, sample()).is_err());
        assert!(data.encode(0, 7).is_err());
        let bytes = data.encode(0, 8).unwrap();
        let resumed = BlockEntities::decode(&data.encode(7, 8).unwrap(), 1).unwrap();
        assert_eq!(resumed.get(0), data.get(7));
        assert_eq!(bytes.len(), data.encoded_len());
        assert_eq!(BlockEntities::decode(&bytes, 8).unwrap(), data);
        assert!(BlockEntities::decode(&bytes, 7).is_err());
        data.clear();
        assert!(data.is_empty());
        assert_eq!(data.encoded_len(), 0);
    }

    #[test]
    fn invalid_lengths_roots_and_duplicate_rows_are_rejected() {
        let mut bytes = vec![0, 0, 0, 1, 0, 0, 0, 4, 10, 0, 0, 0];
        for end in 1..bytes.len() {
            assert!(BlockEntities::decode(&bytes[..end], 2).is_err());
        }
        let duplicate = [bytes.as_slice(), bytes.as_slice()].concat();
        assert!(BlockEntities::decode(&duplicate, 2).is_err());
        bytes[8] = 3;
        assert!(BlockEntities::decode(&bytes, 2).is_err());
        bytes[4..8].fill(255);
        assert!(BlockEntities::decode(&bytes, 2).is_err());
    }
}
