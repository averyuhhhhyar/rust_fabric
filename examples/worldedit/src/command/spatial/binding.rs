// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Bridge only actual API calls. Command masks continue to run entirely
//! in Rust on command edits. The actor's exclusive command guard is also
//! the replay guard. Never lend the sessions map to Java or retain JNI locals.
use super::{Call, Error, JObject, Java, Point, Result, StateId};
use crate::local_session;
use fabric::server::commands::{Context, with_java_player};

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.LiveMask",
    descriptor = "(Lnet/minecraft/commands/CommandSourceStack;JIII)I"
)]
fn invoke(
    java: &mut Java,
    source: &JObject<'_>,
    binding: i64,
    x: i32,
    y: i32,
    z: i32,
) -> fabric::Result<i32> {
}

// A plugin mask may be stateful or inspect edits already flushed. Never
// memoize it by state ID or run it ahead of the block limit.
pub(super) fn custom(source: &mut Context, binding: i64, p: Point) -> Result<bool> {
    match source.with_source_java(|java, raw| invoke(java, raw, binding, p.x, p.y, p.z))? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(Error::message("The mask binding has expired.")),
    }
}

// A Java view of a command mask is valid only within one assignment.
// Return -1 for a stale or reentrant request. Never test its replacement.
#[fabric::java_export(class = "dev.rustfabric.worldedit.CommandMasks")]
fn test<'a>(
    java: &mut Java<'_, 'a>,
    player: JObject<'a>,
    generation: i64,
    x: i32,
    y: i32,
    z: i32,
) -> fabric::Result<i32> {
    let value = with_java_player(java, &player, |source| {
        let Some(id) = source.player_id()? else {
            return Ok(-1);
        };
        if !local_session::mask::matches(&id, generation) {
            return Ok(-1);
        }
        let Some(owner) = local_session::existing(&id) else {
            return Ok(-1);
        };
        let Ok(mut actor) = owner.try_borrow_mut() else {
            return Ok(-1);
        };
        let (state, wands) = actor.in_world(source.dimension()?);
        let pos = source.position()?;
        let mut call = Call {
            source,
            state,
            wands,
            pos,
            is_player: true,
            has_world: true,
            literal: "gmask",
            child_command: false,
            saved_change: None,
        };
        match evaluate(&mut call, Point::new(x, y, z)) {
            Ok(value) if local_session::mask::matches(&id, generation) => Ok(i32::from(value)),
            Err(Error::Game(error)) => Err(error),
            _ => Ok(-1),
        }
    })?;
    Ok(value.unwrap_or(-1))
}

fn evaluate(call: &mut Call, p: Point) -> Result<bool> {
    call.prepare_mask()?;
    let mask = call
        .state
        .mask
        .as_mut()
        .ok_or_else(|| Error::message("No global mask."))?;
    let mut raw = [-1];
    call.source
        .snapshot_points_into(&[[p.x, p.y, p.z]], &mut raw)?;
    let Some(state) = StateId::from_raw(raw[0]) else {
        return Ok(false);
    };
    mask.at(&mut call.state.blocks, call.source, p, state)
}
