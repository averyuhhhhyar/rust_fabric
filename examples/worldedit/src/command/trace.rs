// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! WorldEditCommands.trace and the MaskingExtent branch of EditSession diagnostics.
use super::{
    Arguments, Call, Point,
    feedback::{GRAY, span},
};
use crate::{Error, Expected, Result};
use fabric::{
    java::{JObject, Java},
    server::commands::Context,
};

pub(super) const MODES: &[&str] = &["active", "inactive"];
const MAX_ATTEMPTS: usize = 65_536;

#[derive(Default)]
pub(crate) struct Trace {
    active: bool,
    first: Option<Point>,
    attempts: Vec<[i32; 4]>,
    truncated: bool,
}

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.TraceOrder",
    name = "witness",
    descriptor = "([I)I"
)]
fn witness(java: &mut Java, attempts: &JObject<'_>) -> fabric::Result<i32> {}

impl Trace {
    pub(crate) fn record(&mut self, at: Point, rejected: bool) {
        if !self.active {
            return;
        }
        if rejected {
            self.first.get_or_insert(at);
        }
        if self.attempts.len() == MAX_ATTEMPTS {
            self.truncated = true;
        } else {
            self.attempts.push([at.x, at.y, at.z, i32::from(rejected)]);
        }
    }

    pub(super) fn finish(&mut self, source: &mut Context) -> fabric::Result<()> {
        if !self.active {
            return Ok(());
        }
        let attempts = std::mem::take(&mut self.attempts);
        let truncated = std::mem::take(&mut self.truncated);
        let Some(mut at) = self.first.take() else {
            return Ok(());
        };
        // A bounded diagnostic must never invalidate a larger edit. Keep
        // the first observed rejection if a full ordering would exceed it.
        if attempts.len() > 1 && !truncated {
            let index = source.with_java(|java| {
                let rows = attempts.as_flattened();
                let values = java.env.new_int_array(rows.len())?;
                values.set_region(java.env, 0, rows)?;
                witness(java, &values)
            })?;
            if let Some(&[x, y, z, 1]) = attempts.get(index as usize) {
                at = Point::new(x, y, z);
            }
        }
        source.reply_styled(&[
            span("Trace: Action(s) ", GRAY),
            span("[SET_BLOCK]", GRAY),
            span(" at ", GRAY),
            span(&at.to_string(), GRAY),
            span(" discarded by extent ", GRAY),
            span("com.sk89q.worldedit.extent.MaskingExtent", GRAY),
        ])
    }
}

fn parse(value: &str) -> Result<bool> {
    if value.eq_ignore_ascii_case("active") {
        Ok(true)
    } else if value.eq_ignore_ascii_case("inactive") {
        Ok(false)
    } else {
        Err(Error::invalid(
            "[hookMode]",
            format!("Not a valid argument: {value}"),
            Expected::Choices(MODES),
        ))
    }
}

/// GeneralCommands.watchdog checks for a platform provider after argument
/// conversion. Rust Fabric has no such provider and leaves the server's
/// watchdog and tick scheduling untouched.
pub(super) fn watchdog(_call: &mut Call, args: &mut Arguments) -> Result<()> {
    args.next().map(parse).transpose()?;
    args.finish()?;
    Err(Error::message("This platform has no watchdog hook."))
}

pub(super) fn toggle(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let previous = call.state.trace.active;
    let mode = args.next().map(parse).transpose()?.unwrap_or(!previous);
    args.finish()?;
    let name = if mode { "active" } else { "inactive" };
    if previous == mode {
        return Err(Error::message(format!("Trace mode already {name}.")));
    }
    call.state.trace.active = mode;
    call.info(format!("Trace mode now {name}."))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trace_modes_are_not_boolean_switches() {
        assert!(parse("AcTiVe").unwrap());
        assert!(!parse("inactive").unwrap());
        for input in ["on", "false", "0", "a"] {
            assert!(parse(input).is_err());
        }
    }
    #[test]
    fn inactive_and_oversized_edits_bound_the_diagnostic() {
        let mut trace = Trace::default();
        trace.record(Point::ZERO, true);
        assert_eq!(trace.attempts.capacity(), 0);
        assert!(trace.first.is_none());
        trace.active = true;
        for x in 0..MAX_ATTEMPTS {
            trace.record(Point::new(x as i32, 64, 0), false);
        }
        assert!(!trace.truncated);
        trace.record(Point::new(7, 9, 0), true);
        trace.record(Point::ZERO, true);
        assert!(trace.truncated);
        assert_eq!(trace.attempts.len(), MAX_ATTEMPTS);
        assert_eq!(trace.first, Some(Point::new(7, 9, 0)));
    }
}
