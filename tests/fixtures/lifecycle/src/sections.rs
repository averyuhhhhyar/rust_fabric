//! Differential observation of a live, game-thread FFM section batch.
use fabric::client::sections::{Change, LitSection, LitStream};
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
