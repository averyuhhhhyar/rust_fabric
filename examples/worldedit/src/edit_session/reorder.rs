// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! MultiStageReorder assigns dependent removals and placements to separate
//! stages. Resolve the priorities only for the opt-in multi mode.
use super::{BlockEntities, Context, Edits, Error, MAX_ENTITY_BYTES, Result, StateId};
use crate::history::{BATCH, StageRow};
use fabric::{
    java::{JObject, Java},
    server::blocks::{BlockBatch, BlockPos},
};
use std::{
    collections::{HashMap, hash_map::Entry},
    sync::Arc,
};

#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
pub(crate) enum Reorder {
    Multi,
    #[default]
    Fast,
    None,
}

impl Reorder {
    pub const NAMES: &'static [&'static str] = &["multi", "fast", "none"];
    pub fn parse(input: &str) -> Result<Self> {
        match input.to_ascii_lowercase().as_str() {
            "multi" => Ok(Self::Multi),
            "fast" => Ok(Self::Fast),
            "none" => Ok(Self::None),
            _ => Err(Error::invalid(
                "[reorderMode]",
                format!("Not a valid argument: {input}"),
                crate::Expected::Choices(Self::NAMES),
            )),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Multi => "multi",
            Self::Fast => "fast",
            Self::None => "none",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Priority {
    First,
    Late,
    Last,
    Final,
}

#[derive(Clone, Copy, Debug)]
struct Kind {
    priority: Priority,
    air: bool,
}

#[fabric::java_method(class = "dev.rustfabric.worldedit.PlacementTags", name = "categories")]
fn categories(java: &mut Java, state: i32) -> fabric::Result<i32> {}

fn classify(
    source: &mut Context,
    cache: &mut HashMap<StateId, Kind>,
    state: StateId,
) -> Result<Kind> {
    Ok(match cache.entry(state) {
        Entry::Occupied(e) => *e.get(),
        Entry::Vacant(e) => {
            let key = source.with_java(|java| categories(java, state.raw()))?;
            let name = source.block_name(state)?;
            let (name, _) = crate::function::split_state(&name);
            let direct = match name {
                "minecraft:cactus"
                | "minecraft:sugar_cane"
                | "minecraft:piston_head"
                | "minecraft:moving_piston" => Priority::Final,
                "minecraft:black_bed"
                | "minecraft:blue_bed"
                | "minecraft:brown_bed"
                | "minecraft:cyan_bed"
                | "minecraft:gray_bed"
                | "minecraft:green_bed"
                | "minecraft:light_blue_bed"
                | "minecraft:light_gray_bed"
                | "minecraft:lime_bed"
                | "minecraft:magenta_bed"
                | "minecraft:orange_bed"
                | "minecraft:pink_bed"
                | "minecraft:purple_bed"
                | "minecraft:red_bed"
                | "minecraft:white_bed"
                | "minecraft:yellow_bed"
                | "minecraft:short_grass"
                | "minecraft:tall_grass"
                | "minecraft:rose_bush"
                | "minecraft:dandelion"
                | "minecraft:brown_mushroom"
                | "minecraft:red_mushroom"
                | "minecraft:fern"
                | "minecraft:large_fern"
                | "minecraft:oxeye_daisy"
                | "minecraft:azure_bluet"
                | "minecraft:torch"
                | "minecraft:wall_torch"
                | "minecraft:fire"
                | "minecraft:redstone_wire"
                | "minecraft:carrots"
                | "minecraft:potatoes"
                | "minecraft:wheat"
                | "minecraft:beetroots"
                | "minecraft:cocoa"
                | "minecraft:ladder"
                | "minecraft:lever"
                | "minecraft:redstone_torch"
                | "minecraft:redstone_wall_torch"
                | "minecraft:snow"
                | "minecraft:nether_portal"
                | "minecraft:end_portal"
                | "minecraft:repeater"
                | "minecraft:vine"
                | "minecraft:lily_pad"
                | "minecraft:nether_wart"
                | "minecraft:piston"
                | "minecraft:sticky_piston"
                | "minecraft:tripwire_hook"
                | "minecraft:tripwire"
                | "minecraft:stone_pressure_plate"
                | "minecraft:heavy_weighted_pressure_plate"
                | "minecraft:light_weighted_pressure_plate"
                | "minecraft:comparator"
                | "minecraft:iron_trapdoor"
                | "minecraft:acacia_trapdoor"
                | "minecraft:birch_trapdoor"
                | "minecraft:dark_oak_trapdoor"
                | "minecraft:jungle_trapdoor"
                | "minecraft:oak_trapdoor"
                | "minecraft:spruce_trapdoor"
                | "minecraft:daylight_detector"
                | "minecraft:cake" => Priority::Last,
                "minecraft:water" | "minecraft:lava" | "minecraft:sand" | "minecraft:gravel" => {
                    Priority::Late
                }
                _ => Priority::First,
            };
            *e.insert(Kind {
                priority: match key {
                    -1 | 0 => direct,
                    2 if direct != Priority::Final => Priority::Last,
                    2 | 3 => Priority::Final,
                    _ => return Err(Error::message("Unknown block placement priority.")),
                },
                air: key < 0,
            })
        }
    })
}

// Every migration between state IDs and NBT changes the table visitation
// order. Keep those requests until the running fastutil tables resolve them.
#[derive(Default)]
struct Stage<'a> {
    writes: Vec<StageRow<'a>>,
}
impl<'a> Stage<'a> {
    fn put(&mut self, p: BlockPos, state: StateId, tag: Option<&'a Arc<[u8]>>) {
        self.writes.push((p, state, tag));
    }
}

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.BatchOrder",
    name = "positions",
    descriptor = "([I)I"
)]
fn positions(java: &mut Java, keys: &JObject<'_>) -> fabric::Result<i32> {}

fn key(at: BlockPos, tagged: bool) -> [i32; 3] {
    use crate::util::collection;
    let group = collection::group(at.x, at.y, at.z);
    let cell = collection::inner(at.x, at.y, at.z);
    [
        group as i32,
        (group >> 32) as i32,
        if tagged { !cell } else { cell },
    ]
}

/// Return the last row for each cell in the order of the world's BlockMap.
/// Only integer coordinates and a partition bit are sent to the adapter.
fn ordered<'a>(source: &mut Context, rows: Vec<StageRow<'a>>) -> Result<Vec<StageRow<'a>>> {
    const PAGE: usize = 4096;
    if rows.len() < 2 {
        return Ok(rows);
    }
    let indices = source.with_java(|java| {
        let keys = java.env.new_int_array(rows.len() * 3)?;
        let mut words = vec![[0; 3]; PAGE.min(rows.len())];
        for (page, part) in rows.chunks(PAGE).enumerate() {
            for (target, &(at, _, tag)) in words.iter_mut().zip(part) {
                *target = key(at, tag.is_some());
            }
            keys.set_region(
                java.env,
                (page * PAGE * 3) as i32,
                words[..part.len()].as_flattened(),
            )?;
        }
        let count = positions(java, &keys)? as usize;
        if count == 0 || count > rows.len() {
            return Ok(Vec::new());
        }
        let mut indices = vec![0; count];
        keys.get_region(java.env, 0, &mut indices)?;
        Ok(indices)
    })?;
    select(&rows, &indices)
}

fn select<'a>(rows: &[StageRow<'a>], indices: &[i32]) -> Result<Vec<StageRow<'a>>> {
    let invalid = || Error::message("Invalid batch traversal.");
    if indices.is_empty() || indices.len() > rows.len() {
        return Err(invalid());
    }
    let mut seen = vec![false; rows.len()];
    let mut sorted = Vec::with_capacity(indices.len());
    for &i in indices {
        let at = i as usize;
        if std::mem::replace(seen.get_mut(at).ok_or_else(invalid)?, true) {
            return Err(invalid());
        }
        sorted.push(rows[at]);
    }
    Ok(sorted)
}

// CLEAR_FINAL, CLEAR_LAST, CLEAR_LATE, FIRST, LATE, LAST, FINAL.
#[derive(Default)]
struct Stages<'a>([Stage<'a>; 7]);
impl<'a> Stages<'a> {
    fn put(
        &mut self,
        at: BlockPos,
        old: Priority,
        next: Kind,
        state: StateId,
        tag: Option<&'a Arc<[u8]>>,
        air: StateId,
    ) {
        if old != Priority::First {
            let clear = &mut self.0[3 - old as usize];
            if next.air {
                clear.put(at, state, tag);
                return;
            }
            clear.put(at, air, None);
        }
        self.0[3 + next.priority as usize].put(at, state, tag);
    }
}

// Limit the live multi-stage plan, independently of the smaller JNI windows.
// Fast and none still stream an arbitrary number of windows into an edit.
const MAX_REQUESTS: usize = 2_097_152;
const MAX_TAG_BYTES: usize = 64 * 1024 * 1024;

pub(crate) fn check_size(rows: usize, encoded_tags: usize) -> Result<()> {
    if rows > MAX_REQUESTS || encoded_tags > MAX_TAG_BYTES {
        return Err(Error::message(
            "Multi-stage buffer exceeded 2097152 requests or 64 MiB of tags. Use //reorder fast.",
        ));
    }
    Ok(())
}

struct Window {
    edits: Edits,
    tags: BlockEntities,
}

impl Window {
    fn requested(&self) -> impl Iterator<Item = StageRow<'_>> {
        self.edits
            .iter()
            .enumerate()
            .map(|(i, (at, state))| (at, state, self.tags.get(i)))
    }

    fn original<'a>(&'a self, before: &'a BlockBatch) -> impl Iterator<Item = StageRow<'a>> {
        self.edits
            .iter()
            .enumerate()
            .filter_map(move |(i, (p, _))| {
                Some((
                    p,
                    StateId::from_raw(before.states[i])?,
                    before.entities.get(i),
                ))
            })
    }
}

// A tag's source is independent of its position in the output sequence.
// At most BATCH requests occupy a window, even when tag bytes fill it first.
#[derive(Default)]
pub(crate) struct Queue {
    windows: Vec<Window>,
    rows: usize,
    tag_bytes: usize,
}

impl Queue {
    pub(crate) fn would_overflow(&self, edits: &Edits, tags: &BlockEntities) -> bool {
        self.rows + edits.len() > MAX_REQUESTS
            || self.tag_bytes + tags.encoded_len() > MAX_TAG_BYTES
    }

    // NONE still buffers edits. ChangeSetExtent sees requests before the
    // buffer commits, including identical states that the world rejects.
    pub(crate) fn write_plain(
        self,
        source: &mut Context,
        history: Option<&mut crate::history::ChangeSet>,
        mut observe: impl FnMut(BlockPos, i32),
    ) -> Result<()> {
        if self.rows == 0 {
            return Ok(());
        }
        let rows = self.windows.iter().flat_map(Window::requested).collect();
        let plan = Plan(ordered(source, rows)?);
        let mut initial = Vec::new();
        if history.is_some() {
            let mut bytes = self.tag_bytes;
            for input in &self.windows {
                let points: Vec<_> = input.edits.iter().map(|(p, _)| [p.x, p.y, p.z]).collect();
                let before = source.snapshot_points_with_entities(&points)?;
                if before.states.len() != points.len() || before.next_row.is_some() {
                    return Err(Error::message("Incomplete batch snapshot."));
                }
                bytes += before.entities.encoded_len();
                check_size(self.rows, bytes)?;
                initial.push(before);
            }
        }
        let mut completed = 0;
        let result = plan.submit(|edits, tags| {
            crate::history::write_batches(source, edits, tags, |start, old| {
                completed += old.states.len();
                for ((at, _), raw) in edits.iter().skip(start).zip(old.states) {
                    observe(at, raw);
                }
            })
        });
        if let Some(history) = history {
            if result.is_ok() {
                self.remember_plain(history, &initial, self.rows != plan.0.len());
            } else if completed > 0 {
                // A failed transfer may have committed only a physical prefix.
                let original = self
                    .windows
                    .iter()
                    .zip(&initial)
                    .flat_map(|(input, before)| input.original(before));
                history.record_partial_stages(original, plan.rows().take(completed));
            }
        }
        result
    }

    fn remember_plain(
        &self,
        history: &mut crate::history::ChangeSet,
        initial: &[BlockBatch],
        repeats: bool,
    ) {
        let mut buffered = HashMap::new();
        for (input, before) in self.windows.iter().zip(initial) {
            for (i, (at, next, tag)) in input.requested().enumerate() {
                history.affected += 1;
                let Some(state) = StateId::from_raw(before.states[i]) else {
                    continue;
                };
                let first = (state, before.entities.get(i));
                // BatchingExtent's reads first consult the pending block map.
                let (old, previous) = if repeats {
                    buffered.insert(at, (next, tag)).unwrap_or(first)
                } else {
                    first
                };
                history.record(at, old, next, previous, tag);
            }
        }
    }

    pub(crate) fn push(&mut self, edits: &mut Edits, tags: &mut BlockEntities) -> Result<()> {
        if edits.len() > BATCH || tags.iter().any(|(row, _)| row >= edits.len()) {
            return Err(Error::message("Invalid multi-stage input window."));
        }
        if edits.is_empty() {
            return Ok(());
        }
        let rows = self.rows + edits.len();
        let bytes = self.tag_bytes + tags.encoded_len();
        check_size(rows, bytes)?;
        self.windows.push(Window {
            edits: std::mem::take(edits),
            tags: std::mem::take(tags),
        });
        self.rows = rows;
        self.tag_bytes = bytes;
        Ok(())
    }

    /// MultiStageReorder compares requests against the unmodified extent.
    /// No window may change a later window's supports before its snapshot.
    pub(crate) fn write(
        self,
        source: &mut Context,
        history: Option<&mut crate::history::ChangeSet>,
    ) -> Result<()> {
        if self.windows.is_empty() {
            return Ok(());
        }
        let air = source
            .block_state("minecraft:air")?
            .ok_or_else(|| Error::message("Missing air block."))?;
        let mut initial = Vec::new();
        let mut cache = HashMap::new();
        let mut stages = Stages::default();
        let mut bytes = self.tag_bytes;
        for input in &self.windows {
            let points: Vec<_> = input.edits.iter().map(|(p, _)| [p.x, p.y, p.z]).collect();
            let before = if history.is_some() {
                source.snapshot_points_with_entities(&points)?
            } else {
                let mut states = vec![-1; points.len()];
                source.snapshot_points_into(&points, &mut states)?;
                BlockBatch {
                    states,
                    ..BlockBatch::default()
                }
            };
            if before.states.len() != points.len() || before.next_row.is_some() {
                return Err(Error::message("Incomplete multi-stage snapshot."));
            }
            bytes += before.entities.encoded_len();
            check_size(self.rows, bytes)?;
            for (row, ((at, state), &prior)) in input.edits.iter().zip(&before.states).enumerate() {
                let Some(old) = StateId::from_raw(prior) else {
                    continue;
                };
                let old = classify(source, &mut cache, old)?;
                let next = classify(source, &mut cache, state)?;
                stages.put(at, old.priority, next, state, input.tags.get(row), air);
            }
            if history.is_some() {
                initial.push(before);
            }
        }

        // SetBlockMap visits each priority table via entrySet. All seven
        // passes target one BatchingExtent, which commits via forEach.
        let mut combined = Vec::with_capacity(self.rows);
        for stage in stages.0 {
            combined.extend(ordered(source, stage.writes)?);
        }
        let plan = Plan(ordered(source, combined)?);
        let mut completed = 0;
        let result = plan.submit(|batch, entities| {
            crate::history::write_batches(source, batch, entities, |_, old| {
                completed += old.states.len();
            })
        });
        if let Some(history) = history {
            if result.is_ok() {
                // Count the logical edits, including repeated locations.
                for (input, before) in self.windows.iter().zip(initial) {
                    remember(history, &before, &input.edits, &input.tags);
                }
            } else if completed > 0 {
                // Only rows which actually reached the world may be undone.
                let original = self
                    .windows
                    .iter()
                    .zip(&initial)
                    .flat_map(|(input, before)| input.original(before));
                history.record_partial_stages(original, plan.rows().take(completed));
            }
        }
        result
    }
}

// Borrow tags directly from the queued windows. Duplicate destinations
// retain only the winning tag, without translating sparse row numbers.
struct Plan<'a>(Vec<StageRow<'a>>);
impl<'a> Plan<'a> {
    fn rows(&self) -> impl Iterator<Item = StageRow<'a>> + '_ {
        self.0.iter().copied()
    }

    fn submit(&self, mut write: impl FnMut(&Edits, &BlockEntities) -> Result<()>) -> Result<()> {
        let mut batch = Edits::with_capacity(self.0.len().min(BATCH));
        let mut entities = BlockEntities::default();
        for (at, state, tag) in self.rows() {
            if batch.len() == BATCH
                || tag.is_some_and(|t| entities.encoded_len() + 8 + t.len() > MAX_ENTITY_BYTES)
            {
                write(&batch, &entities)?;
                batch.clear();
                entities.clear();
            }
            if let Some(tag) = tag {
                entities.insert(batch.len(), Arc::clone(tag))?;
            }
            batch.push(at, state);
        }
        if !batch.is_empty() {
            write(&batch, &entities)?;
        }
        Ok(())
    }
}

fn remember(
    history: &mut crate::history::ChangeSet,
    before: &BlockBatch,
    edits: &Edits,
    tags: &BlockEntities,
) {
    for (row, ((at, after), &raw)) in edits.iter().zip(&before.states).enumerate() {
        if let Some(old) = StateId::from_raw(raw) {
            history.affected += usize::from(old != after);
            history.record(at, old, after, before.entities.get(row), tags.get(row));
        }
    }
}

#[cfg(test)]
mod counts {
    use super::*;
    use crate::history::ChangeSet;
    fn id(n: i32) -> StateId {
        StateId::from_raw(n).unwrap()
    }

    #[test]
    fn logical_attempts_compare_against_the_original_even_for_duplicates() {
        let at = BlockPos::new(1, 2, 3);
        let mut edits = Edits::default();
        for n in [5, 5, 6] {
            edits.push(at, id(n));
        }
        let before = BlockBatch {
            states: vec![6, 6, 6],
            ..BlockBatch::default()
        };
        let mut history = ChangeSet::default();
        remember(&mut history, &before, &edits, &BlockEntities::default());
        assert_eq!(history.affected, 2);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn batch_keys_separate_nbt_from_ids_without_losing_coordinates() {
        assert_eq!(key(BlockPos::new(0, 0, 0), false), [0, 0, 0]);
        assert_eq!(key(BlockPos::new(0, 0, 0), true), [0, 0, -1]);
        assert_eq!(key(BlockPos::new(-1, -1, -1), false), [-1, -1, 0xfffff]);
        assert_eq!(key(BlockPos::new(-1, -1, -1), true), [-1, -1, !0xfffff]);
    }

    #[test]
    fn multi_stage_capacity_is_checked_before_transfers() {
        assert!(check_size(MAX_REQUESTS, MAX_TAG_BYTES).is_ok());
        assert!(check_size(MAX_REQUESTS + 1, 0).is_err());
        assert!(check_size(1, MAX_TAG_BYTES + 1).is_err());
        let mut queue = Queue {
            rows: MAX_REQUESTS,
            ..Default::default()
        };
        let mut edits = Edits::default();
        edits.push(BlockPos::new(0, 0, 0), StateId::from_raw(1).unwrap());
        assert!(
            queue
                .push(&mut edits, &mut BlockEntities::default())
                .is_err()
        );
        assert_eq!(edits.len(), 1);
        assert!(queue.would_overflow(&edits, &BlockEntities::default()));
        assert!(queue.windows.is_empty());
    }

    #[test]
    fn invalid_stage_windows_leave_inputs_intact() {
        let mut queue = Queue::default();
        let mut edits = Edits::default();
        let mut tags = BlockEntities::default();
        let point = BlockPos::new(1, 2, 3);
        let state = StateId::from_raw(5).unwrap();
        edits.push(point, state);
        tags.insert(1, Arc::from([10, 0, 0, 0])).unwrap();
        assert!(queue.push(&mut edits, &mut tags).is_err());
        assert_eq!((edits.len(), tags.len()), (1, 1));
        for _ in 0..BATCH {
            edits.push(point, state);
        }
        assert!(queue.push(&mut edits, &mut tags).is_err());
        assert_eq!((edits.len(), tags.len()), (BATCH + 1, 1));
        assert!(queue.windows.is_empty());
    }

    #[test]
    fn physical_windows_preserve_sparse_source_tags_across_the_row_limit() {
        let id = |n| StateId::from_raw(n).unwrap();
        // 65,535 clears, then 65,536 placements. The first placement
        // ends a transfer and the second starts another. Split the input
        // early as if a previous batch had exhausted its tag budget.
        let mut queue = Queue::default();
        let mut edits = Edits::default();
        let mut tags = BlockEntities::default();
        let mut clears = Vec::new();
        for i in 0..BATCH {
            let p = BlockPos::new(i as i32, 0, 0);
            if i != 0 {
                clears.push((p, id(0), None));
            }
            if [0, 1, BATCH - 1].contains(&i) {
                tags.insert(edits.len(), Arc::from([10, 0, 0, 1, 0, 1, 65, i as u8, 0]))
                    .unwrap();
            }
            edits.push(p, id(1));
            if i == 0 {
                queue.push(&mut edits, &mut tags).unwrap();
            }
        }
        queue.push(&mut edits, &mut tags).unwrap();
        let placements: Vec<_> = queue
            .windows
            .iter()
            .flat_map(|input| {
                input
                    .edits
                    .iter()
                    .enumerate()
                    .map(|(i, (p, s))| (p, s, input.tags.get(i)))
            })
            .collect();
        let plan = Plan(clears.into_iter().chain(placements).collect());
        let mut count = 0;
        plan.submit(|batch, entities| {
            if count == 0 {
                assert_eq!(batch.len(), BATCH);
                assert_eq!(entities.len(), 1);
                assert_eq!(entities.get(BATCH - 1).unwrap()[7], 0);
            } else {
                assert_eq!(batch.len(), BATCH - 1);
                assert_eq!(entities.len(), 2);
                assert_eq!(entities.get(0).unwrap()[7], 1);
                assert_eq!(entities.get(BATCH - 2).unwrap()[7], 255);
            }
            assert!(
                batch.iter().eq(plan
                    .rows()
                    .skip(count)
                    .take(batch.len())
                    .map(|(p, s, _)| (p, s)))
            );
            count += batch.len();
            Ok(())
        })
        .unwrap();
        assert_eq!(count, 2 * BATCH - 1);
        let mut calls = 0;
        let result = plan.submit(|_, _| {
            calls += 1;
            Err(Error::message("interrupted"))
        });
        assert!(result.is_err());
        assert_eq!(calls, 1);
    }

    #[test]
    fn clear_dependent_before_support_and_keep_migrations_until_traversal() {
        let id = |n| StateId::from_raw(n).unwrap();
        let mut stages = Stages::default();
        let at = BlockPos::new(0, 0, 0);
        let wall = BlockPos::new(1, 0, 0);
        let dependent = Kind {
            priority: Priority::Last,
            air: false,
        };
        let tag: Arc<[u8]> = Arc::from([10, 0, 0, 0]);
        stages.put(at, Priority::Final, dependent, id(2), None, id(0));
        stages.put(at, Priority::Final, dependent, id(3), Some(&tag), id(0));
        stages.put(
            wall,
            Priority::First,
            Kind {
                priority: Priority::First,
                air: false,
            },
            id(1),
            None,
            id(0),
        );
        let writes: Vec<_> = stages.0.into_iter().flat_map(|s| s.writes).collect();
        assert_eq!(
            writes,
            [
                (at, id(0), None),
                (at, id(0), None),
                (wall, id(1), None),
                (at, id(2), None),
                (at, id(3), Some(&tag))
            ]
        );
        assert_eq!(
            select(&writes, &[2, 4]).unwrap(),
            [(wall, id(1), None), (at, id(3), Some(&tag))]
        );
        for bad in [&[][..], &[-1], &[5], &[2, 2]] {
            assert!(select(&writes, bad).is_err());
        }
        assert_eq!(Reorder::parse("FAST").unwrap(), Reorder::Fast);
        assert!(Reorder::parse("multi_stage").is_err());
    }
}
