// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! WorldEditCommands.trace and the MaskingExtent branch of EditSession diagnostics.
use super::{
    Arguments, Call, Point,
    feedback::{GRAY, span},
};
use crate::{Error, Expected, Result, util::collection};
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

// Use the same partition as BlockMap without reconstructing a selected
// coordinate from a key that discards the top six bits of X and Z.
fn packed_rows<E>(
    attempts: &[[i32; 4]],
    mut write: impl FnMut(i32, &[i32]) -> std::result::Result<(), E>,
) -> std::result::Result<(), E> {
    let mut page = [[0; 4]; 1024];
    let mut offset = 0;
    for chunk in attempts.chunks(page.len()) {
        let rows = &mut page[..chunk.len()];
        for (row, &[x, y, z, rejected]) in rows.iter_mut().zip(chunk) {
            let key = collection::group(x, y, z);
            *row = [
                key as i32,
                (key >> 32) as i32,
                collection::inner(x, y, z),
                rejected,
            ];
        }
        write(offset, rows.as_flattened())?;
        offset += rows.as_flattened().len() as i32;
    }
    Ok(())
}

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
                let values = java.env.new_int_array(attempts.as_flattened().len())?;
                packed_rows(&attempts, |offset, data| {
                    values.set_region(java.env, offset, data)
                })?;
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
    fn trace_keys_keep_group_halves_and_partial_pages_in_order() {
        let mut attempts = vec![[-1, -1, -1, 1]; 1025];
        attempts[1024] = [64, 256, 128, 0];
        let mut received = Vec::new();
        packed_rows(&attempts, |offset, data| {
            assert_eq!(offset as usize, received.len());
            received.extend_from_slice(data);
            Ok::<_, ()>(())
        })
        .unwrap();
        assert!(
            received[..4096]
                .as_chunks::<4>()
                .0
                .iter()
                .all(|row| *row == [-1, -1, 0xfffff, 1])
        );
        assert_eq!(received[4096..], [1 | (2 << 20), 256, 0, 0]);
        assert_eq!(packed_rows(&attempts, |_, _| Err(7)), Err(7));
    }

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
