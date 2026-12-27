// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Translation of HistoryCommands.
use super::{Arguments, Call};
use crate::{Error, Result};

pub(super) fn clear(call: &mut Call, args: &mut Arguments) -> Result<()> {
    args.finish()?;
    call.state.history = Default::default();
    call.info("History cleared.")
}

pub(super) fn undo_redo(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let times = args
        .peek()
        .and_then(crate::util::numbers::integer)
        .map(|n| {
            args.next();
            n.max(1)
        })
        .unwrap_or(1);
    let redo = call.literal == "redo";
    if let Some(name) = args.next() {
        args.finish()?;
        let permission = if redo {
            "worldedit:history.redo.other"
        } else {
            "worldedit:history.undo.other"
        };
        if !call.source.has_permission(permission)? {
            return Err(Error::message(
                "You are not permitted to do that. Are you in the right mode?",
            ));
        }
        return Err(Error::message(format!("Unable to find session for {name}")));
    }
    let policy = super::performance::policy(call.state.effects);
    let done = call.source.with_block_updates(policy, |source| {
        let mut done = 0;
        for _ in 0..times {
            match call.state.history.step(source, redo, call.state.reorder) {
                Ok(true) => done += 1,
                Ok(false) => break,
                Err(error) => return Ok(Err(error)),
            }
        }
        Ok(Ok(done))
    })??;
    if done == 0 {
        return Err(Error::message(format!("Nothing left to {}.", call.literal)));
    }
    let action = if redo { "Redid" } else { "Undid" };
    call.info(format!("{action} {done} available edits."))
}
