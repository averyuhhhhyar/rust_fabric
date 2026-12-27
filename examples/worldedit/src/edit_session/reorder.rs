// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! MultiStageReorder assigns dependent removals and placements to separate
//! stages. Resolve the priorities only for the opt-in multi mode.
use super::{BlockEntities, Context, Edits, Error, Result, StateId};
use fabric::{
    java::Java,
    server::blocks::{BlockBatch, BlockPos},
};
use std::collections::{HashMap, hash_map::Entry};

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

#[derive(Default)]
struct Stage {
    // The most recent value wins per position in each stage.
    slots: HashMap<BlockPos, usize>,
    writes: Vec<(BlockPos, StateId, Option<usize>)>,
}

impl Stage {
    fn put(&mut self, p: BlockPos, state: StateId, row: Option<usize>) {
        let write = (p, state, row);
        match self.slots.entry(p) {
            Entry::Occupied(e) => self.writes[*e.get()] = write,
            Entry::Vacant(e) => {
                e.insert(self.writes.len());
                self.writes.push(write);
            }
        }
    }
}

// CLEAR_FINAL, CLEAR_LAST, CLEAR_LATE, FIRST, LATE, LAST, FINAL.
#[derive(Default)]
struct Stages([Stage; 7]);
impl Stages {
    fn put(
        &mut self,
        at: BlockPos,
        old: Priority,
        next: Kind,
        state: StateId,
        row: usize,
        air: StateId,
    ) {
        if old != Priority::First {
            let clear = &mut self.0[3 - old as usize];
            if next.air {
                clear.put(at, state, Some(row));
                return;
            }
            clear.put(at, air, None);
        }
        self.0[3 + next.priority as usize].put(at, state, Some(row));
    }
}

/// MultiStageReorder compares every request against the unmodified extent.
/// ChangeSetExtent observes those requests before clear and placement stages
/// collapse repeats or trigger neighbor updates on a later position.
pub(crate) fn write(
    source: &mut Context,
    edits: &Edits,
    tags: &BlockEntities,
    history: Option<&mut crate::history::ChangeSet>,
) -> Result<()> {
    if edits.is_empty() {
        return Ok(());
    }
    let coords: Vec<_> = edits.iter().map(|(p, _)| [p.x, p.y, p.z]).collect();
    let before = if history.is_some() {
        source.snapshot_points_with_entities(&coords)?
    } else {
        let mut states = vec![-1; coords.len()];
        source.snapshot_points_into(&coords, &mut states)?;
        BlockBatch {
            states,
            ..BlockBatch::default()
        }
    };
    let air = source
        .block_state("minecraft:air")?
        .ok_or_else(|| Error::message("Missing air block."))?;
    let mut cache = HashMap::new();
    let mut stages = Stages::default();
    for (row, ((at, state), &prior)) in edits.iter().zip(&before.states).enumerate() {
        let Some(old) = StateId::from_raw(prior) else {
            continue;
        };
        let old = classify(source, &mut cache, old)?;
        let next = classify(source, &mut cache, state)?;
        stages.put(at, old.priority, next, state, row, air);
    }
    let mut writes = Edits::with_capacity(edits.len());
    let mut entities = BlockEntities::default();
    for stage in stages.0 {
        for (at, state, row) in stage.writes {
            if let Some(tag) = row.and_then(|i| tags.get(i)) {
                entities.insert(writes.len(), tag.clone())?;
            }
            writes.push(at, state);
        }
    }
    let mut completed = 0;
    let result = crate::history::write_batches(source, &writes, &entities, |start, old| {
        completed = start + old.states.len();
    });
    if let Some(history) = history {
        // A budget failure may leave only temporary removals in the world.
        // In that case remember only the completed physical prefix. Never
        // replay an intended placement that did not reach the server.
        if result.is_ok() {
            remember(history, &before, edits, tags);
        } else if completed > 0 {
            history.record_partial_stages(&before, edits, &writes, &entities, completed);
        }
    }
    result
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
    fn clear_dependent_before_support_and_replace_only_last_value() {
        let id = |n| StateId::from_raw(n).unwrap();
        let mut stages = Stages::default();
        let at = BlockPos::new(0, 0, 0);
        let wall = BlockPos::new(1, 0, 0);
        let dependent = Kind {
            priority: Priority::Last,
            air: false,
        };
        stages.put(at, Priority::Final, dependent, id(2), 0, id(0));
        stages.put(at, Priority::Final, dependent, id(3), 1, id(0));
        stages.put(
            wall,
            Priority::First,
            Kind {
                priority: Priority::First,
                air: false,
            },
            id(1),
            2,
            id(0),
        );
        let writes: Vec<_> = stages.0.into_iter().flat_map(|s| s.writes).collect();
        assert_eq!(
            writes,
            [
                (at, id(0), None),
                (wall, id(1), Some(2)),
                (at, id(3), Some(1))
            ]
        );
        assert_eq!(Reorder::parse("FAST").unwrap(), Reorder::Fast);
        assert!(Reorder::parse("multi_stage").is_err());
    }
}
