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
    if let Some(name) = args.next() {
        args.finish()?;
        return Err(Error::message(format!("Unable to find session for {name}")));
    }
    let redo = call.literal == "redo";
    let mut done = 0;
    for _ in 0..times {
        if !call.state.history.step(call.source, redo)? {
            break;
        }
        done += 1;
    }
    if done == 0 {
        return Err(Error::message(format!("Nothing left to {}.", call.literal)));
    }
    let action = if redo { "Redid" } else { "Undid" };
    call.info(format!("{action} {done} available edits."))
}
