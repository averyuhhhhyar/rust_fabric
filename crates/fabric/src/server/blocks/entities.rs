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

/// Pass this policy directly to Minecraft's destroyBlock. Suppression refers
/// to ordinary loot, not arbitrary effects from modded block callbacks.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BlockDrops {
    Spawn,
    Suppress,
}

/// Why the next input position was not consumed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DestroyStop {
    /// The old block entity did not fit. Retry the unprocessed suffix with
    /// a fresh budget. No progress at the maximum means a tag is too large.
    EntityLimit,
    /// Minecraft refused the non-air block. Do not retry automatically.
    Refused,
}

/// Completed rows in input order. Nonnegative entries are previous state
/// IDs of destroyed blocks. Air and out-of-world positions occupy -1 rows.
#[derive(Debug, Default)]
#[must_use = "check stopped and retain the completed prefix for undo"]
pub struct DestroyedBlocks {
    pub states: Vec<i32>,
    /// Previous tags indexed by the corresponding input row.
    pub entities: BlockEntities,
    /// If stopped, states.len() is the first unprocessed input index.
    pub stopped: Option<DestroyStop>,
}

fn destruction_status(
    done: i32,
    reason: i32,
    count: usize,
) -> Result<(usize, Option<DestroyStop>)> {
    let done = usize::try_from(done).map_err(|_| invalid())?;
    let stopped = match reason {
        0 if done == count => None,
        1 if done < count => Some(DestroyStop::EntityLimit),
        2 if done < count => Some(DestroyStop::Refused),
        _ => return Err(invalid()),
    };
    Ok((done, stopped))
}

impl Context<'_, '_> {
    /// Destroy blocks in order in this command's level on the server thread.
    /// Uses Minecraft's ordinary destroyBlock, including its fluid replacement,
    /// neighbor updates, light propagation and events. A write can change a
    /// later input position. Duplicate positions are read anew. Block update
    /// overrides for setBlock are not applied. An exception from Java can
    /// leave partial changes and propagates without a returned batch.
    pub fn destroy_blocks(
        &mut self,
        points: &[[i32; 3]],
        drops: BlockDrops,
    ) -> Result<DestroyedBlocks> {
        self.destroy_blocks_with_budget(points, drops, MAX_ENTITY_BYTES)
    }

    /// Like [Self::destroy_blocks], with a smaller cap on encoded prior tags.
    /// At most [MAX_BATCH] points and [MAX_ENTITY_BYTES] tag bytes per call.
    pub fn destroy_blocks_with_budget(
        &mut self,
        points: &[[i32; 3]],
        drops: BlockDrops,
        budget: usize,
    ) -> Result<DestroyedBlocks> {
        if !fabric_bindings::SERVER_DESTROY_BLOCKS {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.destroy_blocks]__");
        }
        if points.len() > MAX_BATCH || budget > MAX_ENTITY_BYTES {
            return Err(invalid());
        }
        if points.is_empty() {
            return Ok(DestroyedBlocks::default());
        }
        let [address, length] = crate::server::transfers::input(points.as_flattened())?;
        let obj = self
            .env
            .call_method(
                self.raw,
                jni_str!("destroyBlocks"),
                jni_sig!("(JIZI)[I"),
                &[
                    address,
                    length,
                    JValue::Bool(drops == BlockDrops::Spawn),
                    JValue::Int(budget as i32),
                ],
            )?
            .l()?;
        let mut states = self.read_ids(obj, points.len() + 3)?;
        let [done, reason, size] = *states.last_chunk().ok_or_else(invalid)?;
        let (done, stopped) = destruction_status(done, reason, points.len())?;
        states.truncate(done);
        let entities = self.take_entities(usize::try_from(size).map_err(|_| invalid())?, done)?;
        Ok(DestroyedBlocks {
            states,
            entities,
            stopped,
        })
    }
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
        let entities = self.take_entities(size, states.len())?;
        Ok(BlockBatch {
            states,
            entities,
            next_row,
        })
    }

    fn take_entities(&mut self, size: usize, rows: usize) -> Result<BlockEntities> {
        if size == 0 {
            return Ok(BlockEntities::default());
        }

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
        BlockEntities::decode(&self.env.convert_byte_array(&*array)?, rows)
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
    #[test]
    fn destruction_status_identifies_the_first_unconsumed_row() {
        assert!(matches!(destruction_status(2, 0, 2), Ok((2, None))));
        assert!(matches!(
            destruction_status(0, 1, 2),
            Ok((0, Some(DestroyStop::EntityLimit)))
        ));
        assert!(matches!(
            destruction_status(1, 2, 2),
            Ok((1, Some(DestroyStop::Refused)))
        ));
        for (done, reason) in [(-1, 0), (0, 0), (3, 0), (2, 1), (2, 2), (1, 3)] {
            assert!(destruction_status(done, reason, 2).is_err());
        }
    }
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
