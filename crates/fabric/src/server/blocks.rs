//! Owned game-state IDs and section-friendly batch transfers.
//!
//! IDs are valid for the running Minecraft registry. Store canonical names,
//! rather than raw IDs, in persistent files. Batches have a shared limit so
//! large jobs can tile without exhausting the JVM local-reference table.
use super::commands::{Context, invalid};
mod entities;
mod properties;
use crate::Result;
pub use entities::{
    BlockBatch, BlockDrops, BlockEntities, DestroyStop, DestroyedBlocks, MAX_ENTITY_BYTES,
};
use fabric_bindings::{BlockId, Registry};
use jni::{
    JValue, jni_sig, jni_str,
    objects::{Auto, JIntArray, JObject},
};
pub use properties::BlockProperty;

/// Maximum positions per JNI transfer. An operation may comprise many batches.
pub const MAX_BATCH: usize = 1 << 20;

/// A nonnegative Minecraft block-state registry index.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct StateId(i32);

impl StateId {
    pub const fn from_raw(id: i32) -> Option<Self> {
        if id >= 0 { Some(Self(id)) } else { None }
    }
    pub const fn raw(self) -> i32 {
        self.0
    }
}

/// Invariant, position-independent attributes of a registered block state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StateTraits {
    pub air: bool,
    pub legacy_solid: bool,
    pub liquid: bool,
    pub block_entity: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BlockPos {
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }
}

/// Inclusive rectangular volume. Array order is X fastest, then Z, then Y.
#[derive(Clone, Copy, Debug)]
pub struct Volume {
    pub min: BlockPos,
    pub max: BlockPos,
}

impl Volume {
    pub fn size(self) -> Option<usize> {
        let width = |lo: i32, hi: i32| usize::try_from(i64::from(hi) - i64::from(lo) + 1).ok();
        let x = width(self.min.x, self.max.x)?;
        let y = width(self.min.y, self.max.y)?;
        let z = width(self.min.z, self.max.z)?;
        x.checked_mul(z)?.checked_mul(y).filter(|n| *n > 0)
    }
}

/// Contiguous (x, y, z, state) records. Construct on a worker from owned
/// data, then submit in order on the server thread.
#[derive(Default)]
pub struct Edits {
    pub(super) words: Vec<i32>,
}
impl Edits {
    pub fn with_capacity(positions: usize) -> Self {
        Self {
            words: Vec::with_capacity(4 * positions.min(MAX_BATCH)),
        }
    }
    pub fn push(&mut self, pos: BlockPos, state: StateId) {
        self.words.extend([pos.x, pos.y, pos.z, state.raw()]);
    }
    pub fn clear(&mut self) {
        self.words.clear();
    }
    pub fn len(&self) -> usize {
        self.words.len() / 4
    }
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (BlockPos, StateId)> + '_ {
        self.words
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[x, y, z, id]| (BlockPos::new(x, y, z), StateId(id)))
    }
}

fn retain() -> Result<()> {
    if fabric_bindings::SERVER_BLOCKS {
        Ok(())
    } else {
        fabric_bindings::omitted("__rustfabric_use_v2[server.blocks]__")
    }
}

impl<'local> Context<'_, 'local> {
    /// Share MinecraftServer::blocks with commands, loading keys on first use.
    /// These block IDs and raw Minecraft state IDs are distinct numbering systems.
    pub fn blocks(&mut self) -> Result<&'static Registry<BlockId>> {
        fabric_bindings::command_blocks(self.env, self.bridge)
    }

    /// Read the state's intrinsic attributes. Neither collision shapes nor live
    /// block-entity values can be inferred from these flags.
    pub fn state_traits(&mut self, id: StateId) -> Result<Option<StateTraits>> {
        retain()?;
        let flags = self
            .env
            .call_method(
                self.raw,
                jni_str!("stateTraits"),
                jni_sig!("(I)I"),
                &[JValue::Int(id.raw())],
            )?
            .i()?;
        Ok((flags >= 0).then_some(StateTraits {
            air: flags & 1 != 0,
            legacy_solid: flags & 2 != 0,
            liquid: flags & 4 != 0,
            block_entity: flags & 8 != 0,
        }))
    }

    /// Parse a Minecraft state string such as minecraft:oak_log[axis=x].
    pub fn block_state(&mut self, name: &str) -> Result<Option<StateId>> {
        retain()?;
        let input = Auto::new(self.env.new_string(name)?);
        let id = self
            .env
            .call_method(
                self.raw,
                jni_str!("blockState"),
                jni_sig!("(Ljava/lang/String;)I"),
                &[JValue::Object(&input)],
            )?
            .i()?;
        Ok(StateId::from_raw(id))
    }

    pub fn block_name(&mut self, id: StateId) -> Result<String> {
        retain()?;
        let obj = self
            .env
            .call_method(
                self.raw,
                jni_str!("blockName"),
                jni_sig!("(I)Ljava/lang/String;"),
                &[JValue::Int(id.raw())],
            )?
            .l()?;
        self.string(obj)
    }

    fn read_ids(&self, obj: JObject<'local>, len: usize) -> Result<Vec<i32>> {
        let array = Auto::new(self.env.cast_local::<JIntArray>(obj)?);
        if array.len(self.env)? != len {
            return Err(invalid());
        }
        let mut values = vec![0; len];
        array.get_region(self.env, 0, &mut values)?;
        Ok(values)
    }

    /// Copy a volume without creating per-block Java objects or JNI handles.
    pub fn snapshot(&mut self, region: Volume) -> Result<Vec<i32>> {
        if !fabric_bindings::SERVER_SNAPSHOT {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.snapshot]__");
        }
        let count = region
            .size()
            .filter(|n| *n <= MAX_BATCH)
            .ok_or_else(invalid)?;
        let Volume { min, max } = region;
        let args = [min.x, min.y, min.z, max.x, max.y, max.z].map(JValue::Int);
        let obj = self
            .env
            .call_method(
                self.raw,
                jni_str!("snapshot"),
                jni_sig!("(IIIIII)[I"),
                &args,
            )?
            .l()?;
        self.read_ids(obj, count)
    }

    /// Apply a batch on the server thread. Return the old state for each
    /// successful write and -1 for unchanged, rejected or invalid positions.
    pub fn apply(&mut self, edits: &Edits) -> Result<Vec<i32>> {
        if !fabric_bindings::SERVER_APPLY {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.apply]__");
        }
        if edits.len() > MAX_BATCH {
            return Err(invalid());
        }
        if edits.is_empty() {
            return Ok(Vec::new());
        }
        let input = Auto::new(JIntArray::new(self.env, edits.words.len())?);
        input.set_region(self.env, 0, &edits.words)?;
        let obj = self
            .env
            .call_method(
                self.raw,
                jni_str!("apply"),
                jni_sig!("([I)[I"),
                &[JValue::Object(&input)],
            )?
            .l()?;
        self.read_ids(obj, edits.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_rejects_inversion_and_overflow() {
        let min = BlockPos::new(i32::MIN, i32::MIN, i32::MIN);
        let max = BlockPos::new(i32::MAX, i32::MAX, i32::MAX);
        assert_eq!(Volume { min, max }.size(), None);
        assert_eq!(Volume { min: max, max: min }.size(), None);
        assert_eq!(Volume { min, max: min }.size(), Some(1));
    }

    #[test]
    fn reusable_edits_preserve_coordinates_order_and_duplicates() {
        let changes = [
            (BlockPos::new(-1, -64, 10), StateId(3)),
            (BlockPos::new(-1, -64, 10), StateId(0)),
        ];
        let mut edits = Edits::default();
        for (pos, id) in changes {
            edits.push(pos, id);
        }
        assert!(edits.iter().eq(changes));
        edits.clear();
        assert!(edits.is_empty());
        assert_eq!(StateId::from_raw(-1), None);
    }
}
