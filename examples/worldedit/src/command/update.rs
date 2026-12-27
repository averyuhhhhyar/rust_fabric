// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! RegionCommands.update and SideEffectSetConverter. This explicitly applies
//! effects to existing states and does not create a history operation.
use super::{Arguments, Call, Error, Result, StateId, performance};
use crate::{
    history::BATCH,
    util::side_effect_set::{SideEffect, SideEffectSet, State},
};
use fabric::{
    java::{JObject, Java},
    server::{blocks::Volume, commands::Context},
};

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.ApplyEffects",
    name = "apply",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;[II)V"
)]
fn apply(
    java: &mut Java,
    level: &JObject<'_>,
    points: &JObject<'_>,
    effects: i32,
) -> fabric::Result<()> {
}

fn parse(input: &str) -> Result<SideEffectSet> {
    let mut set = SideEffectSet::none();
    for word in input.split(',') {
        let effect = performance::effect(word).ok_or_else(|| {
            Error::bad_value(
                "[sideEffectSet]",
                format!(
                    "No enum constant com.sk89q.worldedit.util.SideEffect.{}",
                    word.to_uppercase()
                ),
                "any side effects",
            )
        })?;
        set = set.with(effect, State::On);
    }
    Ok(set)
}

fn flags(set: SideEffectSet) -> i32 {
    SideEffect::ALL
        .into_iter()
        .filter(|&effect| set.should_apply(effect))
        .fold(0, |bits, effect| bits | (1 << effect as u8))
}

pub(super) fn suggest(input: &str) -> Vec<String> {
    let word = input.rsplit(',').next().unwrap_or_default();
    let prefix = &input[..input.len() - word.len()];
    performance::SUPPORTED
        .iter()
        .copied()
        .map(SideEffect::name)
        .filter(|name| name.starts_with(word) && !input.split(',').any(|part| part == *name))
        .map(|name| format!("{prefix}{name}"))
        .collect()
}

fn flush(source: &mut Context, points: &mut Vec<[i32; 3]>, effects: i32) -> Result<()> {
    if !points.is_empty() {
        source.with_level_java(|java, level| {
            let xyz = points.as_flattened();
            let cells = java.env.new_int_array(xyz.len())?;
            cells.set_region(java.env, 0, xyz)?;
            apply(java, level, &cells, effects)
        })?;
        points.clear();
    }
    Ok(())
}

pub(super) fn update(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let effects = flags(args.next().map(parse).transpose()?.unwrap_or_default());
    args.finish()?;
    let selection = call.selection()?;
    selection.bounds.checked_len()?;
    let settings = crate::settings::load(call.source)?;
    let limit = call
        .state
        .change_limit
        .unwrap_or(settings.default_change_limit);
    let mut points = Vec::new();
    for (visited, point) in selection
        .bounds
        .points()
        .filter(|&p| selection.contains(p))
        .enumerate()
    {
        // The change limiter is outside the region mask.
        if limit >= 0 && visited >= limit as usize {
            flush(call.source, &mut points, effects)?;
            return Err(Error::ChangeLimit(limit));
        }
        let masked = call.state.mask.is_some();
        if let Some(mask) = &mut call.state.mask {
            // An earlier update can alter the state tested by a later mask.
            let pos = point.into();
            let raw = call.source.snapshot(Volume { min: pos, max: pos })?[0];
            let Some(state) = StateId::from_raw(raw) else {
                continue;
            };
            if !mask.test(&mut call.state.blocks, call.source, state)? {
                continue;
            }
        }
        points.push([point.x, point.y, point.z]);
        if masked || points.len() == BATCH {
            flush(call.source, &mut points, effects)?;
        }
    }
    flush(call.source, &mut points, effects)?;
    call.info("Applied side effects to the selection.")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_and_explicit_lists_keep_network_and_poi() {
        assert_eq!(flags(SideEffectSet::defaults()), 0xc7);
        assert_eq!(flags(parse("events").unwrap()), 0xe0);
        assert_eq!(flags(parse("neighbors,LIGHTING,neighbors").unwrap()), 0xc3);
        for word in ["none", "all", "lighting=off", "neighbors,"] {
            assert!(parse(word).is_err());
        }
    }
}
