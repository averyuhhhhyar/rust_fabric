//! Bounded subscriptions to loaded client sections near the camera. Java
//! reports a state's metadata once per world. Rust maps it once and hands
//! owned cells to the callback, which may send them to a worker.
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
    pub map_color: u32,
    pub glass_color: Option<u32>,
    /// North, east, south, west, low bit first for connected blocks.
    pub connections: u8,
    pub emission: u8,
    /// Fluid height in ninths of a block, zero outside water.
    pub water_height: u8,
}

/// Cells are indexed by `x | (z << 4) | (y << 8)`. A change contains no
/// references to JVM objects. Reset precedes new data on level replacement.
#[derive(Clone, Debug)]
pub enum Change {
    Reset,
    Remove([i32; 3]),
    Replace([i32; 3], Arc<[u32; 4096]>),
}

/// Register one client stream for this mod. Work is prioritized by distance,
/// and the adapter never requests a chunk load.
pub struct Stream {
    /// Radius in sections, 0 through 8 inclusive.
    pub radius: u8,
    /// Maximum nonempty sections supplied per client tick, 1 through 64.
    pub per_tick: u8,
    /// Convert a newly encountered block state to a mod-specific word.
    pub map: fn(BlockInfo<'_>) -> u32,
    pub changed: fn(Change),
}

static STREAM: OnceLock<Stream> = OnceLock::new();

impl Stream {
    pub fn install(self) {
        if !fabric_bindings::CLIENT_SECTIONS {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[client.sections]__");
        }
        assert!(
            self.radius <= 8 && (1..=64).contains(&self.per_tick),
            "invalid client section budget"
        );
        assert!(
            STREAM.set(self).is_ok(),
            "client section stream already installed"
        );
    }
}

#[doc(hidden)]
pub fn settings() -> i32 {
    STREAM
        .get()
        .map_or(0, |s| i32::from(s.radius) | (i32::from(s.per_tick) << 8))
}

fn word(bytes: &mut &[u8]) -> Option<u32> {
    let (n, rest) = bytes.split_first_chunk()?;
    *bytes = rest;
    Some(u32::from_be_bytes(*n))
}

fn state<'a>(data: &mut &'a [u8]) -> Option<BlockInfo<'a>> {
    let state_id = i32::try_from(word(data)?).ok()?;
    let map_color = word(data)?;
    let tint = word(data)?;
    let flags = word(data)?;
    let len = word(data)? as usize;
    let (name, rest) = data.split_at_checked(len)?;
    *data = rest;
    let key = std::str::from_utf8(name).ok()?;
    if key.is_empty() || flags & !0xfff3 != 0 || flags >> 12 > 9 {
        return None;
    }
    Some(BlockInfo {
        state_id,
        key,
        air: flags & 1 != 0,
        solid_render: flags & 2 != 0,
        map_color: map_color & 0xffffff,
        glass_color: (tint != u32::MAX).then_some(tint & 0xffffff),
        connections: (flags >> 4 & 15) as u8,
        emission: (flags >> 8 & 15) as u8,
        water_height: (flags >> 12) as u8,
    })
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

/// Validate the complete envelope before changing the palette or calling a mod.
/// A malformed tail must not turn the beginning of a batch into a partial reset.
struct Batch<'a> {
    reset: bool,
    additions: Vec<BlockInfo<'a>>,
    sections: Vec<([i32; 3], &'a [i32])>,
}

impl<'a> Batch<'a> {
    fn read(
        stream: &Stream,
        current: &Palette,
        records: &'a [i32],
        mut metadata: &'a [u8],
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
            let info = state(&mut metadata)?;
            if additions.len() == 4096 * remaining
                || exists(info.state_id)
                || !new.insert(info.state_id)
            {
                return None;
            }
            additions.push(info);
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
            let (ids, rest) = rest.split_at_checked(count as usize)?;
            if !ids.is_empty() {
                remaining = remaining.checked_sub(1)?;
                if ids.iter().any(|&id| !exists(id) && !new.contains(&id)) {
                    return None;
                }
            }
            sections.push((at, ids));
            records = rest;
        }
        Some(Self {
            reset,
            additions,
            sections,
        })
    }

    fn deliver(self, stream: &Stream, palette: &RefCell<Palette>) {
        if self.reset {
            palette.replace(Palette::default());
            (stream.changed)(Change::Reset);
        }
        for info in self.additions {
            let value = (stream.map)(info);
            palette
                .borrow_mut()
                .insert(info.state_id, value)
                .expect("validated palette entry");
        }
        for (at, ids) in self.sections {
            let change = if ids.is_empty() {
                Change::Remove(at)
            } else {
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
                Change::Replace(at, cells)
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
    let stream = STREAM.get().expect("inactive section stream");
    PALETTE.with(|current| {
        let batch = Batch::read(stream, &current.borrow(), records, palette)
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
            assert!(Batch::read(&TEST_STREAM, &old, &full, &entry[..end]).is_none());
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
            assert!(Batch::read(&TEST_STREAM, &old, records, &entry).is_none());
        }
        assert!(Batch::read(&TEST_STREAM, &old, &full, &entry.repeat(2)).is_none());
        assert!(Batch::read(&TEST_STREAM, &old, &[0], &metadata(7)).is_none());
        let mut bad = entry.clone();
        *bad.last_mut().unwrap() = 0xff;
        assert!(Batch::read(&TEST_STREAM, &old, &full, &bad).is_none());
        let mut over = vec![1];
        over.extend([0, 0, 0, 1, i32::MAX].repeat(3));
        assert!(Batch::read(&TEST_STREAM, &old, &over, &entry).is_none());
        assert_eq!(old.get(7), Some(8));
        assert!(old.sparse.is_empty());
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
                let batch = Batch::read(&stream, &p.borrow(), words, data).unwrap();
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
