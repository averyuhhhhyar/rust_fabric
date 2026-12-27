// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! FAST commits SideEffectExtent after placement. One BlockMap spans every
//! transfer window in the edit, and repeated coordinates keep the last prior state.
use super::{Context, Error, Result, reorder::Reorder};
use crate::util::{
    collection,
    side_effect_set::{SideEffect, SideEffectSet, State},
};
use fabric::{
    java::{JObject, Java},
    server::blocks::{BlockPos, StateId},
};

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.TraceOrder",
    name = "positions",
    descriptor = "([I)I"
)]
fn order(java: &mut Java, keys: &JObject<'_>) -> fabric::Result<i32> {}

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.ApplyEffects",
    name = "commit",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;[III)V"
)]
fn apply(
    java: &mut Java,
    level: &JObject<'_>,
    rows: &JObject<'_>,
    count: i32,
    effects: i32,
) -> fabric::Result<()> {
}

const PAGE: usize = 4096;

fn flags(effects: SideEffectSet) -> i32 {
    SideEffect::ALL
        .into_iter()
        .filter(|&effect| {
            if effect == SideEffect::Lighting {
                effects.state(effect) == State::On
            } else {
                effects.should_apply(effect)
            }
        })
        .fold(0, |bits, effect| bits | (1 << effect as u8))
}

#[derive(Default)]
pub(crate) struct PostEdit {
    rows: Vec<[i32; 4]>,
}

impl PostEdit {
    pub fn record(&mut self, mode: Reorder, at: BlockPos, after: StateId, previous: i32) {
        if mode == Reorder::Fast {
            // The block transfer reports -1 for unchanged and rejected
            // rows. Confirm an unchanged row against the live chunk first.
            let old = if previous < 0 { !after.raw() } else { previous };
            self.rows.push([at.x, at.y, at.z, old]);
        }
    }

    pub fn commit(self, source: &mut Context, effects: SideEffectSet) -> Result<()> {
        let rows = self.rows;
        if rows.is_empty() {
            return Ok(());
        }
        let words = rows
            .len()
            .checked_mul(3)
            .filter(|n| i32::try_from(*n).is_ok())
            .ok_or_else(|| Error::message("Too many post-edit updates."))?;
        let valid = source.with_level_java(|java, level| {
            // Ask the running version of fastutil for the table visitation
            // order. Only indices cross back, never live Java references.
            let keys = java.env.new_int_array(words)?;
            let size = PAGE.min(rows.len());
            let mut packed = vec![[0; 3]; size];
            for (i, chunk) in rows.chunks(size).enumerate() {
                for (dst, &[x, y, z, _]) in packed.iter_mut().zip(chunk) {
                    let group = collection::group(x, y, z);
                    *dst = [
                        group as i32,
                        (group >> 32) as i32,
                        collection::inner(x, y, z),
                    ];
                }
                keys.set_region(
                    java.env,
                    (i * size * 3) as i32,
                    packed[..chunk.len()].as_flattened(),
                )?;
            }
            let n = order(java, &keys)? as usize;
            if n == 0 || n > rows.len() {
                return Ok(false);
            }
            let mut indices = vec![0; size];
            let mut writes = vec![[0; 4]; size];
            let batch = java.env.new_int_array(size * 4)?;
            let policy = flags(effects);
            for start in (0..n).step_by(size) {
                let count = (n - start).min(size);
                keys.get_region(java.env, start as i32, &mut indices[..count])?;
                for (write, &index) in writes.iter_mut().zip(&indices[..count]) {
                    let Some(row) = rows.get(index as usize) else {
                        return Ok(false);
                    };
                    *write = *row;
                }
                batch.set_region(java.env, 0, writes[..count].as_flattened())?;
                apply(java, level, &batch, count as i32, policy)?;
            }
            Ok(true)
        })?;
        if !valid {
            return Err(Error::message("Invalid post-edit traversal."));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_records_each_prior_without_dropping_zero_or_unchanged() {
        let mut post = PostEdit::default();
        let p = BlockPos::new(-17, 159, 32);
        let next = StateId::from_raw(23).unwrap();
        for mode in [Reorder::Multi, Reorder::None, Reorder::Fast] {
            for prior in [0, 10, -1] {
                post.record(mode, p, next, prior);
            }
        }
        assert_eq!(
            post.rows,
            [[-17, 159, 32, 0], [-17, 159, 32, 10], [-17, 159, 32, !23]]
        );
    }

    #[test]
    fn delayed_lighting_does_not_request_per_block_light_checks() {
        let defaults = SideEffectSet::defaults();
        assert_eq!(flags(defaults), 0b1100_0111);
        assert_eq!(
            flags(defaults.with(SideEffect::Lighting, State::Delayed)),
            0b1100_0110
        );
    }
}
