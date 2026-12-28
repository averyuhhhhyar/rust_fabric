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
// Four ordinary edit windows, 4 MiB of rows in each language. The JVM
// adapter also caps the number of sparsely occupied BlockMap groups.
const MAX_ATTEMPTS: usize = 262_144;

const BLOCK: i32 = 1;
const BIOME: i32 = 2;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
struct Failure {
    at: Point,
    actions: i32,
}

impl Failure {
    fn label(self) -> &'static str {
        match self.actions {
            BLOCK => "[SET_BLOCK]",
            BIOME => "[SET_BIOME]",
            _ => "[SET_BLOCK, SET_BIOME]",
        }
    }
    // TracingExtent records an EnumSet per location. A later successful
    // write never erases a failure recorded earlier at the same point.
    fn at_row(attempts: &[[i32; 4]], index: i32) -> Option<Self> {
        let &[x, y, z, rejected] = attempts.get(index as usize)?;
        if rejected <= 0 {
            return None;
        }
        let mut actions = rejected;
        for &[a, b, c, flag] in attempts {
            if flag > 0 && (a, b, c) == (x, y, z) {
                actions |= flag;
            }
        }
        Some(Self {
            at: Point::new(x, y, z),
            actions,
        })
    }
}

#[derive(Default)]
pub(crate) struct Trace {
    active: bool,
    copy_only: bool,
    world: std::collections::HashMap<Point, bool>,
    first_same: Option<Point>,
    first: Option<Failure>,
    attempts: Vec<[i32; 4]>,
    truncated: bool,
}

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.TraceOrder",
    name = "witness",
    descriptor = "([I)J"
)]
fn witness(java: &mut Java, attempts: &JObject<'_>) -> fabric::Result<i64> {}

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
    pub(crate) fn active(&self) -> bool {
        self.active
    }

    pub(crate) fn set_active(&mut self, active: bool) {
        if active != self.active {
            *self = Self {
                active,
                ..Self::default()
            };
        }
    }

    pub(crate) fn record(&mut self, at: Point, rejected: bool) {
        self.attempt(at, if rejected { BLOCK } else { 0 });
    }

    pub(crate) fn record_biome(&mut self, at: Point, rejected: bool) {
        self.attempt(at, if rejected { BIOME } else { 0 });
    }

    fn attempt(&mut self, at: Point, failure: i32) {
        if !self.active {
            return;
        }
        if failure != 0 {
            let first = self.first.get_or_insert(Failure {
                at,
                actions: failure,
            });
            if first.at == at {
                first.actions |= failure;
            }
        }
        if self.truncated {
            return;
        }
        if self.attempts.len() == MAX_ATTEMPTS || self.attempts.try_reserve(1).is_err() {
            self.truncated = true;
            return;
        }
        self.attempts.push([at.x, at.y, at.z, failure]);
    }

    pub(super) fn copied(&mut self) {
        self.copy_only = self.active;
    }

    // TracingExtent records a false world.setBlock result. BlockBatch
    // stores -1 for unchanged or rejected writes, including states with
    // no history entry. A nonnegative receipt is a successful write,
    // even when only the block entity changed. Keep repeated writes
    // coalesced so unchanged copies of a changed cell stay silent.
    pub(crate) fn world_result(&mut self, at: Point, previous: i32) {
        if !self.active {
            return;
        }
        let unchanged = previous < 0;
        if unchanged {
            self.first_same.get_or_insert(at);
        }
        if self.truncated {
            return;
        }
        if self.world.len() == MAX_ATTEMPTS || self.world.try_reserve(1).is_err() {
            self.truncated = true;
            return;
        }
        self.world
            .entry(at)
            .and_modify(|same| *same &= unchanged)
            .or_insert(unchanged);
    }

    fn report(source: &mut Context, at: Point, label: &str, extent: &str) -> fabric::Result<()> {
        source.reply_styled(&[
            span("Trace: Action(s) ", GRAY),
            span(label, GRAY),
            span(" at ", GRAY),
            span(&at.to_string(), GRAY),
            span(" discarded by extent ", GRAY),
            span(extent, GRAY),
        ])
    }

    fn mark_unchanged(&mut self) -> Option<Point> {
        let mut found = None;
        if self.first_same.is_some() {
            for [x, y, z, flags] in &mut self.attempts {
                let at = Point::new(*x, *y, *z);
                if *flags == 0 && self.world.get(&at) == Some(&true) {
                    *flags = -1;
                    found.get_or_insert(at);
                }
            }
        }
        found
    }

    pub(super) fn finish(&mut self, source: &mut Context) -> fabric::Result<()> {
        if !self.active {
            return Ok(());
        }
        // Drop every command's rows, including on Java or feedback errors.
        let mut current = std::mem::replace(
            self,
            Self {
                active: true,
                ..Self::default()
            },
        );
        if current.copy_only {
            return source.reply("Trace: No extent was used.", super::feedback::ERROR);
        }
        let mut masked = current.first;
        let mut same = if current.truncated {
            current.first_same
        } else {
            current.mark_unchanged()
        };
        if same.is_none() && masked.is_none() {
            return Ok(());
        }
        let attempts = &current.attempts;
        if attempts.len() > 1 && !current.truncated {
            let indices = source.with_java(|java| {
                let values = java.env.new_int_array(attempts.as_flattened().len())?;
                packed_rows(attempts, |offset, data| {
                    values.set_region(java.env, offset, data)
                })?;
                witness(java, &values)
            })?;
            if let Some(selected) = Failure::at_row(attempts, indices as i32) {
                masked = Some(selected);
            }
            if let Some([x, y, z, -1]) = attempts.get((indices as u64 >> 32) as usize) {
                same = Some(Point::new(*x, *y, *z));
            }
        }
        // Stock puts stacks in a HashMap keyed by extent identities. Emit
        // one representative per stack in a deterministic order here.
        if let Some(failure) = masked {
            Self::report(
                source,
                failure.at,
                failure.label(),
                "com.sk89q.worldedit.extent.MaskingExtent",
            )?;
        }
        if let Some(at) = same {
            Self::report(
                source,
                at,
                "[SET_BLOCK]",
                "com.sk89q.worldedit.extent.world.SideEffectExtent",
            )?;
        }
        Ok(())
    }
}

fn parse(value: &str) -> Result<bool> {
    match crate::internal::command::literal_key(value).as_ref() {
        "active" => Ok(true),
        "inactive" => Ok(false),
        _ => Err(Error::invalid(
            "[hookMode]",
            format!("Not a valid argument: {value}"),
            Expected::Choices(MODES),
        )),
    }
}

/// Resolve the platform provider after Piston has parsed the argument.
pub(super) fn watchdog(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let mode = args
        .next()
        .map(parse)
        .transpose()?
        .unwrap_or(call.state.watchdog_disabled);
    args.finish()?;
    if !crate::edit_session::watchdog::available(call.source)? {
        return Err(Error::message("This platform has no watchdog hook."));
    }
    let name = if mode { "active" } else { "inactive" };
    if mode != call.state.watchdog_disabled {
        return Err(Error::message(format!("Watchdog hook already {name}.")));
    }
    let id = call.source.player_id()?.unwrap_or_default();
    crate::local_session::set_watchdog(&id, call.state, mode)?;
    call.info(format!("Watchdog hook now {name}."))
}

pub(super) fn toggle(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let previous = call.state.trace.active();
    let mode = args.next().map(parse).transpose()?.unwrap_or(!previous);
    args.finish()?;
    let name = if mode { "active" } else { "inactive" };
    if previous == mode {
        return Err(Error::message(format!("Trace mode already {name}.")));
    }
    let id = call.source.player_id()?.unwrap_or_default();
    crate::local_session::set_command_tracing(&id, call.state, mode)?;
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
    fn masked_biomes_and_blocks_share_a_set_across_windows() {
        let mut trace = Trace {
            active: true,
            ..Trace::default()
        };
        let at = Point::new(31, 161, 30);
        trace.record(at, true);
        for i in 0..65_536 {
            trace.record(Point::new(i % 256, 160, i / 256), false);
        }
        trace.record_biome(at, true);
        trace.record_biome(at, true);
        trace.record(Point::ZERO, true);
        trace.record_biome(Point::new(31, 161, 31), true);
        assert!(!trace.truncated);
        let label = |row| Failure::at_row(&trace.attempts, row).map(Failure::label);
        assert_eq!(label(0), Some("[SET_BLOCK, SET_BIOME]"));
        assert_eq!(label(65538), label(0));
        assert_eq!(label(65539), Some("[SET_BLOCK]"));
        assert_eq!(label(65540), Some("[SET_BIOME]"));
        for row in [-1, 1, 65541] {
            assert_eq!(label(row), None);
        }
    }

    #[test]
    fn unchanged_receipts_coalesce_and_never_erase_mask_failures() {
        let mut t = Trace {
            active: true,
            ..Trace::default()
        };
        let a = Point::ZERO;
        let b = Point::new(1, 0, 0);
        t.record(a, false);
        t.record(b, false);
        t.record_biome(a, true);
        t.world_result(a, -1);
        t.world_result(b, 0);
        t.world_result(b, -1);
        assert_eq!(t.mark_unchanged(), Some(a));
        assert_eq!(t.attempts[0][3], -1);
        assert_eq!(t.attempts[1][3], 0);
        assert_eq!(
            Failure::at_row(&t.attempts, 2).unwrap().label(),
            "[SET_BIOME]"
        );
        assert_eq!(Failure::at_row(&t.attempts, 0), None);
    }

    #[test]
    fn unchanged_paste_and_masked_block_and_biome_are_independent_stacks() {
        let mut trace = Trace {
            active: true,
            ..Trace::default()
        };
        let copied = Point::new(30, 160, 30);
        let masked = Point::new(31, 161, 30);
        let tagged = Point::new(32, 161, 32);
        for at in [copied, masked] {
            trace.record(at, at == masked);
            trace.record_biome(at, at == masked);
        }
        trace.record(tagged, false);
        trace.world_result(copied, -1);
        trace.world_result(tagged, 42);
        assert_eq!(trace.mark_unchanged(), Some(copied));
        assert_eq!(trace.attempts[0][3], -1);
        assert_eq!(trace.attempts[4][3], 0);
        let failed = Failure::at_row(&trace.attempts, 3).unwrap();
        assert_eq!(failed.at, masked);
        assert_eq!(failed.label(), "[SET_BLOCK, SET_BIOME]");
    }

    #[test]
    fn trace_modes_are_not_boolean_switches() {
        assert!(parse("actıve").unwrap());
        assert!(!parse("İnactive").unwrap());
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
        trace.record_biome(Point::new(7, 9, 0), true);
        assert_eq!(
            trace.first,
            Some(Failure {
                at: Point::new(7, 9, 0),
                actions: BLOCK | BIOME
            })
        );
    }
}
