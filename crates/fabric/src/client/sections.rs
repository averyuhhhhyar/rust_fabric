//! Bounded subscriptions to loaded client sections near the camera. Java
//! reports a state's metadata once per world. Rust maps it once and hands
//! owned cells to the callback, which may send them to a worker.
mod light;
mod neighborhood;
pub use light::{LightPlane, Lighting};
pub use neighborhood::{NeighborSection, Neighborhood, SectionStatus};

use std::{
    cell::RefCell,
    sync::{Arc, OnceLock},
};

/// A raw ID belongs to the current runtime registry only. Map colors are
/// sampled at the first encounter. Use the ID or key for an exact lookup.
#[derive(Debug, Clone, Copy)]
pub struct BlockInfo<'a> {
    pub state_id: i32,
    pub key: &'a str,
    pub air: bool,
    pub solid_render: bool,
    /// This state supports a block entity. A specific position may have none.
    pub has_block_entity: bool,
    pub map_color: u32,
    pub glass_color: Option<u32>,
    /// North, east, south, west, low bit first for connected blocks.
    pub connections: u8,
    pub emission: u8,
    /// Fluid height in ninths of a block, zero outside water.
    pub water_height: u8,
}

/// Binary coverage of the six full faces of a stationary leaf model.
/// The bytes borrow the current palette update, like the block's key.
#[derive(Clone, Copy)]
pub struct LeafCoverage<'a>(&'a [u8; 192]);

impl LeafCoverage<'_> {
    /// Faces are ordered −X, +X, −Y, +Y, −Z, +Z. Each face is a 16×16
    /// mask. With X, Y, Z numbered 0, 1, 2, a face perpendicular to axis
    /// `i` uses axes `(i + 1) % 3` and `(i + 2) % 3` for column and row.
    /// Bit `(column + 16 * row) % 32` of word `row / 2` is set for a
    /// covered texel. Rows and columns increase with the world axes.
    pub fn faces(self) -> [[u32; 8]; 6] {
        let (words, _) = self.0.as_chunks::<4>();
        std::array::from_fn(|face| std::array::from_fn(|i| u32::from_be_bytes(words[face * 8 + i])))
    }
}

/// Map supported leaves on the client thread once per state and model set.
pub type LeafMapper = fn(BlockInfo<'_>, LeafCoverage<'_>) -> u32;

/// Cells are indexed by `x | (z << 4) | (y << 8)`. A change contains no
/// references to JVM objects. Reset precedes new data on level replacement.
#[derive(Clone, Debug)]
pub enum Change<T = Cells> {
    Reset,
    Remove([i32; 3]),
    Replace([i32; 3], T),
}

/// One mapped word per block, with X varying fastest, then Z and Y.
pub type Cells = Arc<[u32; 4096]>;

/// Cells and both light planes sampled together on the client thread.
#[derive(Clone, Debug)]
pub struct LitSection {
    pub cells: Cells,
    pub lighting: Lighting,
}

/// A stream of nonempty sections. Empty sections act as removals.
pub type Stream = SectionStream<Cells>;

/// Also report empty sections and changes to lighting alone. A removal means
/// the section left the loaded view, even if it previously held only air.
pub type LitStream = SectionStream<LitSection>;

/// Register one client stream for this mod. Work is prioritized by distance.
/// The adapter never requests a chunk load. Use [`Stream`] or [`LitStream`].
pub struct SectionStream<T> {
    /// Radius in sections, 0 through 8 inclusive.
    pub radius: u8,
    /// Maximum replacement sections supplied per client tick, 1 through 64.
    pub per_tick: u8,
    /// Convert a newly encountered block state to a mod-specific word.
    pub map: fn(BlockInfo<'_>) -> u32,
    pub changed: fn(Change<T>),
}

enum Subscription {
    Blocks(Stream),
    Leaves(Stream, LeafMapper),
    Lit(LitStream),
}
static STREAM: OnceLock<Subscription> = OnceLock::new();

impl<T> SectionStream<T> {
    fn budget(&self) -> i32 {
        assert!(
            self.radius <= 8 && (1..=64).contains(&self.per_tick),
            "invalid client section budget"
        );
        i32::from(self.radius) | (i32::from(self.per_tick) << 8)
    }
}

impl Subscription {
    fn install(self) {
        // Reject invalid settings before claiming the subscription.
        self.settings();
        assert!(
            STREAM.set(self).is_ok(),
            "client section stream already installed"
        );
    }

    fn settings(&self) -> i32 {
        match self {
            Self::Blocks(s) => s.budget(),
            Self::Leaves(s, _) => s.budget() | (1 << 17),
            Self::Lit(s) => s.budget() | (1 << 16),
        }
    }
}

impl Stream {
    pub fn install(self) {
        if !fabric_bindings::CLIENT_SECTIONS {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[client.sections]__");
        }
        Subscription::Blocks(self).install();
    }

    /// Use `leaf` for leaf blocks backed by supported 16×16 cutout faces.
    /// All other states use the stream's regular mapper. Reloading models
    /// resets the stream before any replacement palette is delivered.
    pub fn install_with_leaf_coverage(self, leaf: LeafMapper) {
        if !fabric_bindings::CLIENT_LEAF_COVERAGE {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[client.leaf_coverage]__");
        }
        Subscription::Leaves(self, leaf).install();
    }
}

impl LitStream {
    pub fn install(self) {
        if !fabric_bindings::CLIENT_LIGHT {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[client.light]__");
        }
        Subscription::Lit(self).install();
    }
}

#[doc(hidden)]
pub fn settings() -> i32 {
    STREAM.get().map_or(0, Subscription::settings)
}

fn word(bytes: &mut &[u8]) -> Option<u32> {
    let (n, rest) = bytes.split_first_chunk()?;
    *bytes = rest;
    Some(u32::from_be_bytes(*n))
}

struct Addition<'a> {
    info: BlockInfo<'a>,
    leaf: Option<(LeafMapper, LeafCoverage<'a>)>,
}

fn state<'a>(data: &mut &'a [u8], leaf: Option<LeafMapper>) -> Option<Addition<'a>> {
    let state_id = i32::try_from(word(data)?).ok()?;
    let map_color = word(data)?;
    let tint = word(data)?;
    let flags = word(data)?;
    let len = word(data)? as usize;
    let (name, rest) = data.split_at_checked(len)?;
    *data = rest;
    let key = std::str::from_utf8(name).ok()?;
    if key.is_empty() || flags >> 12 > 9 {
        return None;
    }
    let info = BlockInfo {
        state_id,
        key,
        air: flags & 1 != 0,
        solid_render: flags & 2 != 0,
        has_block_entity: flags & 4 != 0,
        map_color: map_color & 0xffffff,
        glass_color: (tint != u32::MAX).then_some(tint & 0xffffff),
        connections: (flags >> 4 & 15) as u8,
        emission: (flags >> 8 & 15) as u8,
        water_height: (flags >> 12) as u8,
    };
    let leaf = if flags & 8 != 0 {
        // A water height may accompany leaves. Reject ordinary streams,
        // air, glass tints, emitters and any conflicting shape flags.
        if flags & 0xfff != 8 || tint != u32::MAX {
            return None;
        }
        let (faces, rest) = data.split_first_chunk()?;
        *data = rest;
        Some((leaf?, LeafCoverage(faces)))
    } else {
        None
    };
    Some(Addition { info, leaf })
}

#[derive(Default)]
struct Palette {
    // Vanilla and most modded states occupy the dense prefix. Avoid a huge
    // allocation if another mod uses unusually large sparse identifiers.
    dense: Vec<Option<u32>>,
    sparse: std::collections::HashMap<i32, u32>,
}

impl Palette {
    const LIMIT: usize = 1 << 20;

    fn insert(&mut self, id: i32, value: u32) -> Option<()> {
        let index = usize::try_from(id).ok()?;
        let previous = if index < Self::LIMIT {
            if self.dense.len() <= index {
                self.dense.resize(index + 1, None);
            }
            self.dense[index].replace(value)
        } else {
            self.sparse.insert(id, value)
        };
        previous.is_none().then_some(())
    }

    fn get(&self, id: i32) -> Option<u32> {
        if (id as usize) < Self::LIMIT {
            *self.dense.get(id as usize)?
        } else {
            self.sparse.get(&id).copied()
        }
    }
}

// Specialize both validation and delivery. A plain stream never builds or
// retains lighting data, including when a mod links both registration paths.
trait Payload {
    type Extra;
    fn read(words: &mut &[i32]) -> Option<Self::Extra>;
    fn assemble(cells: Cells, extra: Self::Extra) -> Self;
}

impl Payload for Cells {
    type Extra = ();
    fn read(_: &mut &[i32]) -> Option<()> {
        Some(())
    }
    fn assemble(cells: Cells, (): ()) -> Self {
        cells
    }
}

impl Payload for LitSection {
    type Extra = Lighting;
    fn read(words: &mut &[i32]) -> Option<Lighting> {
        Lighting::read(words)
    }
    fn assemble(cells: Cells, lighting: Lighting) -> Self {
        Self { cells, lighting }
    }
}

struct Record<'a, Extra> {
    at: [i32; 3],
    ids: &'a [i32],
    // A removal has no payload.
    extra: Option<Extra>,
}

/// Validate the complete envelope before changing the palette or calling a mod.
/// A malformed tail must not turn the beginning of a batch into a partial reset.
struct Batch<'a, T: Payload> {
    reset: bool,
    additions: Vec<Addition<'a>>,
    sections: Vec<Record<'a, T::Extra>>,
}

impl<'a, T: Payload> Batch<'a, T> {
    fn read(
        stream: &SectionStream<T>,
        current: &Palette,
        records: &'a [i32],
        mut metadata: &'a [u8],
        leaf: Option<LeafMapper>,
    ) -> Option<Self> {
        let (&reset, mut records) = records.split_first()?;
        let reset = match reset {
            0 => false,
            1 => true,
            _ => return None,
        };
        let exists = |id| !reset && current.get(id).is_some();
        let mut new = std::collections::HashSet::new();
        let mut additions = Vec::new();
        let mut sections = Vec::new();
        let mut remaining = usize::from(stream.per_tick);
        while !metadata.is_empty() {
            let addition = state(&mut metadata, leaf)?;
            if additions.len() == 4096 * remaining
                || exists(addition.info.state_id)
                || !new.insert(addition.info.state_id)
            {
                return None;
            }
            additions.push(addition);
        }

        // One tick can replace a whole view and evict the previous one.
        let max_sections = 2 * (2 * usize::from(stream.radius) + 1).pow(3);
        while !records.is_empty() {
            let (&[x, y, z, count], rest) = records.split_first_chunk()?;
            let at = [x, y, z];
            if sections.len() == max_sections
                || at.iter().any(|v| v.unsigned_abs() >= 2_000_000)
                || !matches!(count, 0 | 1 | 4096)
            {
                return None;
            }
            let (ids, mut rest) = rest.split_at_checked(count as usize)?;
            let extra = if ids.is_empty() {
                None
            } else {
                remaining = remaining.checked_sub(1)?;
                if ids.iter().any(|&id| !exists(id) && !new.contains(&id)) {
                    return None;
                }
                Some(T::read(&mut rest)?)
            };
            sections.push(Record { at, ids, extra });
            records = rest;
        }
        Some(Self {
            reset,
            additions,
            sections,
        })
    }

    fn deliver(self, stream: &SectionStream<T>, palette: &RefCell<Palette>) {
        if self.reset {
            palette.replace(Palette::default());
            (stream.changed)(Change::Reset);
        }
        for Addition { info, leaf } in self.additions {
            let value = match leaf {
                Some((map, coverage)) => map(info, coverage),
                None => (stream.map)(info),
            };
            palette
                .borrow_mut()
                .insert(info.state_id, value)
                .expect("validated palette entry");
        }
        for Record { at, ids, extra } in self.sections {
            let change = if let Some(extra) = extra {
                let palette = palette.borrow();
                let value = |id| palette.get(id).expect("validated section state");
                let cells = if let [uniform] = ids {
                    Arc::new([value(*uniform); 4096])
                } else {
                    let mut cells = Arc::new([0; 4096]);
                    for (cell, &id) in Arc::get_mut(&mut cells).unwrap().iter_mut().zip(ids) {
                        *cell = value(id);
                    }
                    cells
                };
                Change::Replace(at, T::assemble(cells, extra))
            } else {
                Change::Remove(at)
            };
            // Never retain a RefCell borrow while executing user code.
            (stream.changed)(change);
        }
    }
}

thread_local! {
    static PALETTE: RefCell<Palette> = RefCell::default();
}

/// Direct, synchronous FFM entrypoint. No borrowed memory goes into Change.
#[doc(hidden)]
pub fn publish(records: &[i32], palette: &[u8]) {
    match STREAM.get().expect("inactive section stream") {
        Subscription::Blocks(s) => dispatch(s, records, palette, None),
        Subscription::Leaves(s, leaf) => dispatch(s, records, palette, Some(*leaf)),
        Subscription::Lit(s) => dispatch(s, records, palette, None),
    }
}

fn dispatch<T: Payload>(
    stream: &SectionStream<T>,
    records: &[i32],
    palette: &[u8],
    leaf: Option<LeafMapper>,
) {
    PALETTE.with(|current| {
        let batch = Batch::read(stream, &current.borrow(), records, palette, leaf)
            .expect("invalid client section batch");
        batch.deliver(stream, current);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metadata(id: i32) -> Vec<u8> {
        [id, 0x123456, -1, 0x302, 5]
            .into_iter()
            .flat_map(i32::to_be_bytes)
            .chain(*b"stone")
            .collect()
    }

    const TEST_STREAM: Stream = Stream {
        radius: 1,
        per_tick: 2,
        map: |info| {
            assert_eq!(
                (info.key, info.emission, info.glass_color),
                ("stone", 3, None)
            );
            info.state_id as u32
        },
        changed: |_| {},
    };

    #[test]
    fn truncated_or_duplicate_metadata_and_invalid_cells_do_not_mutate_the_world() {
        let mut old = Palette::default();
        old.insert(7, 8).unwrap();
        let entry = metadata(i32::MAX);
        let full = [1, -2, 3, 4, 1, i32::MAX];
        for end in 0..entry.len() {
            assert!(Batch::read(&TEST_STREAM, &old, &full, &entry[..end], None).is_none());
        }
        for records in [
            &[2][..],
            &[1, 0],
            &[1, 0, 0, 0, 1, 7],
            &[1, i32::MIN, 1, 2, 0],
            &[1, 0, 0, 0, -1],
            &[1, 0, 0, 0, 2, 0, 0],
            &[1, 0, 0, 0, 4096, 1],
            &[1, 0, 0, 0, 0, 0, 0, 0, 1, -1],
        ] {
            assert!(Batch::read(&TEST_STREAM, &old, records, &entry, None).is_none());
        }
        assert!(Batch::read(&TEST_STREAM, &old, &full, &entry.repeat(2), None).is_none());
        assert!(Batch::read(&TEST_STREAM, &old, &[0], &metadata(7), None).is_none());
        let mut bad = entry.clone();
        *bad.last_mut().unwrap() = 0xff;
        assert!(Batch::read(&TEST_STREAM, &old, &full, &bad, None).is_none());
        let mut over = vec![1];
        over.extend([0, 0, 0, 1, i32::MAX].repeat(3));
        assert!(Batch::read(&TEST_STREAM, &old, &over, &entry, None).is_none());
        assert_eq!(old.get(7), Some(8));
        assert!(old.sparse.is_empty());
    }

    #[test]
    fn face_masks_are_validated_before_palette_changes() {
        let mut entry = metadata(3);
        entry[12..16].copy_from_slice(&0x9008_u32.to_be_bytes());
        entry[20..].copy_from_slice(b"birch");
        for number in 0..48_u32 {
            entry.extend_from_slice(&(0x8001_0001 + number).to_be_bytes());
        }
        fn map(info: BlockInfo<'_>, coverage: LeafCoverage<'_>) -> u32 {
            assert_eq!(info.key, "birch");
            assert_eq!(info.water_height, 9);
            let faces = coverage.faces();
            assert_eq!(faces[0][0], 0x8001_0001);
            assert_eq!(faces[1][2], 0x8001_000b);
            assert_eq!(faces[5][7], 0x8001_0030);
            0xc0ffee
        }
        let words = [1, 0, 0, 0, 1, 3, 1, 2, 3, 1, 4];
        let mut current = Palette::default();
        current.insert(200, 42).unwrap();
        entry.extend(metadata(4));
        let rejected = |data: &[u8], mapper| {
            Batch::read(&TEST_STREAM, &current, &words, data, mapper).is_none()
        };
        assert!(rejected(&entry, None));
        for end in 0..entry.len() {
            assert!(rejected(&entry[..end], Some(map)));
        }
        for invalid in [1, 2, 4, 16, 256, 1 << 16] {
            let mut conflict = entry.clone();
            conflict[12..16].copy_from_slice(&(0x9008_u32 | invalid).to_be_bytes());
            assert!(rejected(&conflict, Some(map)));
        }
        let mut tinted = entry.clone();
        tinted[8..12].fill(0);
        assert!(rejected(&tinted, Some(map)));
        let batch = Batch::read(&TEST_STREAM, &current, &words, &entry, Some(map)).unwrap();
        assert_eq!(current.get(200), Some(42));
        let palette = RefCell::new(current);
        batch.deliver(&TEST_STREAM, &palette);
        assert_eq!(palette.borrow().get(3), Some(0xc0ffee));
        assert_eq!(palette.borrow().get(4), Some(4));
        assert_eq!(palette.borrow().get(200), None);
        assert_eq!(Subscription::Leaves(TEST_STREAM, map).settings(), 0x20201);
    }

    #[test]
    fn light_words_are_mandatory_only_for_replacements_in_a_lit_stream() {
        thread_local! { static SEEN: RefCell<Vec<Change<LitSection>>> = const { RefCell::new(Vec::new()) }; }
        let stream = LitStream {
            radius: 1,
            per_tick: 2,
            map: |info| {
                assert!(info.has_block_entity);
                info.state_id as u32
            },
            changed: |c| SEEN.with_borrow_mut(|seen| seen.push(c)),
        };
        let words = [1, -1, 4, 9, 1, 3, 1, 5, 15, 0, 3, 7, 0];
        let mut bytes = metadata(3);
        bytes[15] |= 4;
        let cache = Palette::default();
        assert!(Batch::read(&stream, &cache, &words[..6], &bytes, None).is_none());
        assert!(Batch::read(&TEST_STREAM, &cache, &words, &bytes, None).is_none());
        let mut malformed = words;
        malformed[8] = 16;
        assert!(Batch::read(&stream, &cache, &malformed, &bytes, None).is_none());
        assert!(SEEN.take().is_empty());
        let batch = Batch::read(&stream, &cache, &words, &bytes, None).unwrap();
        batch.deliver(&stream, &RefCell::default());
        let calls = SEEN.take();
        let [
            Change::Reset,
            Change::Replace([-1, 4, 9], section),
            Change::Remove([0, 3, 7]),
        ] = &calls[..]
        else {
            panic!("unexpected lit batch")
        };
        assert_eq!(section.cells[4095], 3);
        assert_eq!(section.lighting.block, LightPlane::Uniform(5));
        assert_eq!(section.lighting.sky, LightPlane::Uniform(15));
        assert_eq!(Subscription::Lit(stream).settings(), 0x10201);
        assert_eq!(Subscription::Blocks(TEST_STREAM).settings(), 0x0201);
    }

    #[test]
    fn replay_resets_dense_and_sparse_ids_and_delivers_owned_cells() {
        thread_local! { static SEEN: RefCell<Vec<Change>> = const { RefCell::new(Vec::new()) }; }
        let stream = Stream {
            changed: |change| {
                PALETTE.with_borrow_mut(|_| {});
                SEEN.with_borrow_mut(|seen| seen.push(change));
            },
            ..TEST_STREAM
        };
        let metadata = [metadata(0), metadata(i32::MAX)].concat();
        let mut words = vec![1, -2, 0, 7, 1, i32::MAX, 3, 0, -2, 4096];
        words.extend((0..4096).map(|i| if i % 2 == 0 { 0 } else { i32::MAX }));
        PALETTE.with(|p| {
            for (words, data) in [
                (words.as_slice(), metadata.as_slice()),
                (&[0, 3, 0, -2, 0], &[]),
                (&[1], &[]),
            ] {
                let batch = Batch::read(&stream, &p.borrow(), words, data, None).unwrap();
                batch.deliver(&stream, p);
            }
            assert!(p.borrow().dense.is_empty() && p.borrow().sparse.is_empty());
        });
        drop(words);
        drop(metadata);
        let callbacks = SEEN.take();
        let [
            Change::Reset,
            Change::Replace([-2, 0, 7], uniform),
            Change::Replace([3, 0, -2], mixed),
            Change::Remove([3, 0, -2]),
            Change::Reset,
        ] = &callbacks[..]
        else {
            panic!("unexpected section order")
        };
        assert!(uniform.iter().all(|&word| word == i32::MAX as u32));
        assert_eq!(mixed[0], 0);
        assert_eq!(mixed[4095], i32::MAX as u32);
    }
}
