// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Translation of HistoryCommands.
use super::{Arguments, Call};
use crate::{
    Error, Result,
    local_session::{self, LocalSession, expiry::Lookup},
};
use fabric::{
    java::{JObject, Java},
    server::commands::Context,
};

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.HistoryWorld",
    name = "actor",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;"
)]
fn actor(java: &mut Java, level: &JObject<'_>, name: &str, cached: &str) -> fabric::Result<String> {
}

pub(super) fn clear(call: &mut Call, args: &mut Arguments) -> Result<()> {
    args.finish()?;
    call.state.history.clear(call.source)?;
    call.info("History cleared.")
}

fn replay(
    source: &mut Context,
    session: &mut LocalSession,
    times: i32,
    redo: bool,
    cached: Option<&Lookup<'_>>,
) -> Result<i32> {
    let policy = super::performance::write_policy(session.reorder, session.effects);
    source.with_block_updates(policy, |source| {
        let mut done = 0;
        for _ in 0..times {
            if cached.is_some_and(|owner| !owner.current()) {
                return Ok(Err(Error::message("The history entry is unavailable.")));
            }
            match session.history.step(
                source,
                redo,
                session.reorder,
                session.effects,
                cached.map_or("", Lookup::cached_name),
                session.watchdog_disabled,
            ) {
                Ok(true) => done += 1,
                Ok(false) => break,
                Err(error) => return Ok(Err(error)),
            }
        }
        Ok(Ok(done))
    })?
}

fn named(call: &mut Call, times: i32, redo: bool, name: &str) -> Result<i32> {
    let permission = if redo {
        "worldedit:history.redo.other"
    } else {
        "worldedit:history.undo.other"
    };
    // Upstream checks .other even for an explicitly supplied self name.
    if !call.source.has_permission(permission)? {
        return Err(Error::message(
            "You are not permitted to do that. Are you in the right mode?",
        ));
    }
    let missing = || Error::message(format!("Unable to find session for {name}"));
    let owner = Lookup::find(name).ok_or_else(missing)?;
    let identity = call
        .source
        .with_level_java(|java, level| actor(java, level, name, &owner.id))?;
    if identity.is_empty() || !owner.current() {
        return Err(missing());
    }
    if call.source.player_id()?.as_deref() == Some(identity.as_str()) {
        return replay(call.source, call.state, times, redo, None);
    }
    // The map borrow ends before Java can dispatch a nested command. Keep
    // the target exclusively borrowed until the last requested step finishes.
    let session = local_session::existing(&identity).ok_or_else(missing)?;
    let mut target = session
        .try_borrow_mut()
        .map_err(|_| Error::message("An operation is already in progress."))?;
    let state = target.current_mut().ok_or_else(missing)?;
    replay(call.source, state, times, redo, Some(&owner))
}

pub(super) fn undo_redo(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let times = args.optional_integer(1).max(1);
    let redo = call.literal == "redo";
    let name = args.next();
    if name == Some("") {
        return Err(Error::usage("Not enough arguments."));
    }
    args.finish()?;
    let done = match name {
        Some(player) => named(call, times, redo, player)?,
        None => replay(call.source, call.state, times, redo, None)?,
    };
    if done == 0 {
        return Err(Error::message(format!("Nothing left to {}.", call.literal)));
    }
    let action = if redo { "Redid" } else { "Undid" };
    call.info(format!("{action} {done} available edits."))
}
