//! Differential observation of a live, game-thread FFM section batch.
use fabric::client::sections::{Change, LitSection, LitStream, Neighborhood, SectionStatus};
use std::{cell::RefCell, collections::HashMap};

type Observations = HashMap<[i32; 3], (u32, u32)>;

thread_local! {
    static VISIBLE: RefCell<Observations> = RefCell::default();
}

pub fn install() {
    LitStream {
        radius: 1,
        per_tick: 27,
        map: |state| state.state_id as u32 | (u32::from(state.has_block_entity) << 31),
        changed: observe,
    }
    .install();
}

fn observe(change: Change<LitSection>) {
    VISIBLE.with_borrow_mut(|seen| match change {
        Change::Reset => seen.clear(),
        Change::Remove(at) => {
            seen.remove(&at);
        }
        Change::Replace(at, section) => {
            let light = section.lighting;
            let mut hash = u32::from(light.has_skylight);
            for (i, &cell) in section.cells.iter().enumerate() {
                for value in [
                    cell,
                    u32::from(light.block.get(i).unwrap_or(16)),
                    u32::from(light.sky.get(i).unwrap_or(16)),
                ] {
                    hash = hash.wrapping_mul(31).wrapping_add(value);
                }
            }
            let (revision, stored) = seen.entry(at).or_default();
            *revision += 1;
            *stored = hash;
        }
    });
}

#[fabric::java_export(class = "dev.tests.LightProbe", abi = "panama")]
fn observed(x: i32, y: i32, z: i32) -> i64 {
    VISIBLE
        .with_borrow(|seen| {
            let &(revision, hash) = seen.get(&[x, y, z])?;
            Some(i64::from(revision) << 32 | i64::from(hash))
        })
        .unwrap_or(0)
}

// The game test computes this digest separately through the public game APIs.
// Only this one FFM call crosses the boundary for the entire neighborhood.
#[fabric::java_export(
    class = "dev.tests.LightProbe",
    abi = "panama",
    segments = "fingerprint"
)]
fn fingerprint(words: &[i32]) -> i32 {
    let capture = Neighborhood::decode(words).expect("malformed section neighborhood");
    let mut hash = 1_i32;
    let mut add = |value| hash = hash.wrapping_mul(31).wrapping_add(value);
    for axis in capture.center() {
        add(axis);
    }
    for &state in capture.states() {
        add(state);
    }
    for dy in -1..=1 {
        for dz in -1..=1 {
            for dx in -1..=1 {
                let section = capture.section([dx, dy, dz]).unwrap();
                add(match section.status {
                    SectionStatus::Unloaded => 0,
                    SectionStatus::OutsideBuildHeight => 1,
                    SectionStatus::Air => 2,
                    SectionStatus::Populated => 3,
                });
                if let Some(biomes) = section.biomes() {
                    for &biome in biomes {
                        add(biome);
                    }
                }
                let light = &section.lighting;
                add(i32::from(light.has_skylight));
                for i in 0..4096 {
                    add(i32::from(light.block.get(i).unwrap_or(16)));
                    add(i32::from(light.sky.get(i).unwrap_or(16)));
                }
            }
        }
    }
    hash
}
