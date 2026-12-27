// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! GenerationCommands feature placement. Java supplies a bounded, owned
//! plan. Only the normal edit session can apply it or create an undo entry.
use super::{Arguments, Call, Point, Result};
use crate::extent::transfer::Reader;
use crate::{Error, edit_session::EditSession};
use fabric::server::blocks::StateId;
use fabric::{
    java::{JByteArray, JObject, Java},
    server::commands::Context,
};
use std::sync::Arc;

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.FeaturePlacement",
    name = "keys",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;Ljava/lang/String;)Ljava/lang/String;"
)]
fn registry(java: &mut Java, level: &JObject<'_>, kind: &str) -> fabric::Result<String> {}

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.FeaturePlacement",
    name = "generate",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;Ljava/lang/String;Ljava/lang/String;III)[B"
)]
fn generate<'a>(
    java: &mut Java<'_, 'a>,
    level: &JObject<'a>,
    kind: &str,
    key: &str,
    x: i32,
    y: i32,
    z: i32,
) -> fabric::Result<JObject<'a>> {
}

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Tree,
    Feature,
    Structure,
}

impl Kind {
    fn key(self) -> &'static str {
        match self {
            Self::Tree => "tree",
            Self::Feature => "feature",
            Self::Structure => "structure",
        }
    }

    pub(super) fn command(literal: &str) -> Option<Self> {
        match literal {
            "/feature" => Some(Self::Feature),
            "/structure" => Some(Self::Structure),
            _ => None,
        }
    }

    pub(super) fn keys(self, source: &mut Context) -> fabric::Result<String> {
        source.with_level_java(|java, level| registry(java, level, self.key()))
    }
}

pub(super) fn lookup<'a>(keys: &'a str, raw: &str) -> Option<&'a str> {
    keys.lines()
        .find(|key| *key == raw || key.strip_prefix("minecraft:") == Some(raw))
}

struct Change {
    at: Point,
    block: StateId,
    tag: Option<Arc<[u8]>>,
}

fn invalid() -> Error {
    Error::message("Invalid feature placement data.")
}

fn decode(data: &[u8]) -> Result<(bool, Vec<Change>)> {
    // The outcome describes placement, independently of any writes already
    // produced by a failed tree attempt. Only the unsupported code discards it.
    if data == [2] {
        return Err(Error::message(
            "This generator requires unsupported world access.",
        ));
    }
    let (&outcome, body) = data.split_first().ok_or_else(invalid)?;
    let mut input = Reader::new(body, invalid);
    let count = input.int()? as usize;
    if outcome > 1 || count > 65_536 || body.len() < 4 + 16 * count {
        return Err(invalid());
    }
    let mut changes = Vec::with_capacity(count);
    for _ in 0..count {
        let at = Point::new(input.int()?, input.int()?, input.int()?);
        let block = StateId::from_raw(input.int()?).ok_or_else(invalid)?;
        changes.push(Change {
            at,
            block,
            tag: None,
        });
    }
    input.tags(count, |row, tag| changes[row].tag = Some(tag))?;
    Ok((outcome == 1, changes))
}

/// Validate the complete attempt list, including sparse tags, before the
/// first plugin edit. JVM block ids and immutable tags use the original
/// transfer order. A false placement result can still carry real changes.
#[fabric::java_export(class = "dev.rustfabric.worldedit.GenerationRows", abi = "panama")]
fn unpack(data: &[u8], rows: &mut [i32]) -> i32 {
    if data == [2] {
        return 2;
    }
    let Ok((success, changes)) = decode(data) else {
        return -1;
    };
    if rows.len() != changes.len() * 4 {
        return -1;
    }
    for (row, change) in rows.as_chunks_mut::<4>().0.iter_mut().zip(changes) {
        let p = change.at;
        *row = [p.x, p.y, p.z, change.block.raw()];
    }
    i32::from(success)
}

pub(super) fn place(kind: Kind, edit: &mut EditSession, point: Point, key: &str) -> Result<bool> {
    place_masked(kind, edit, point, key, None)
}

pub(super) fn place_masked(
    kind: Kind,
    edit: &mut EditSession,
    point: Point,
    key: &str,
    mut mask: Option<&mut crate::function::Mask>,
) -> Result<bool> {
    // Later placements need to see previous trees, including partial
    // writes from a failed attempt and only the states that passed masks.
    edit.flush()?;
    let data = edit.registry().0.with_level_java(|java, level| {
        let result = generate(java, level, kind.key(), key, point.x, point.y, point.z)?;
        let array = java.env.cast_local::<JByteArray>(result)?;
        java.env.convert_byte_array(&array)
    })?;
    let (success, writes) = decode(&data)?;
    for change in writes {
        edit.queue_masked(
            change.at,
            change.block,
            None,
            change.tag.as_ref(),
            mask.as_deref_mut(),
        )?;
    }
    Ok(success)
}

pub(super) fn run(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let kind = Kind::command(call.literal).expect("registered generation command");
    let (argument, description, success_message) = match kind {
        Kind::Feature => ("<feature>", "configured feature type", "Feature created."),
        Kind::Structure => ("<feature>", "structure type", "Structure created."),
        Kind::Tree => unreachable!("tree placement is handled by forest"),
    };
    let raw = args.required(argument)?;
    let keys = kind.keys(call.source)?;
    let key = lookup(&keys, &raw.to_lowercase()).ok_or_else(|| {
        Error::bad_value(
            argument,
            format!("Not a valid {description}: {raw}"),
            &format!("any {description}"),
        )
    })?;
    args.finish()?;
    call.require_world()?;
    let point = call.origin()?;
    let mut success = false;
    call.edit(|edit| {
        success = place(kind, edit, point, key)?;
        Ok(())
    })?;
    if success {
        call.info(success_message)
    } else {
        Err(Error::message(format!(
            "Failed to generate {}. Is it a valid spot for it?",
            kind.key()
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_owns_coordinates_and_entity_payloads() {
        let mut frame = vec![0];
        for value in [2_i32, -21, -1, 7, 5, 17, 64, -8, 4, 1, 4] {
            frame.extend(value.to_be_bytes());
        }
        frame.extend([10, 0, 0, 0]);
        let (success, rows) = decode(&frame).unwrap();
        assert!(!success, "a failed attempt can still have edits");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].at, Point::new(-21, -1, 7));
        assert_eq!(rows[0].block.raw(), 5);
        assert!(rows[0].tag.is_none());
        assert_eq!(rows[1].at, Point::new(17, 64, -8));
        assert_eq!(rows[1].tag.as_deref(), Some(&[10, 0, 0, 0][..]));
        frame[0] = 1;
        let header = 5 + 2 * 16;
        assert!(decode(&frame[..header]).unwrap().0);
        for end in 0..frame.len() {
            if end != header {
                assert!(decode(&frame[..end]).is_err(), "{end}");
            }
        }
        for offset in [0, 1, 17, 33, 37, 41, 45] {
            let mut corrupt = frame.clone();
            corrupt[offset] = 255;
            assert!(decode(&corrupt).is_err(), "{offset}");
        }
        assert!(decode(&[2]).is_err());
        assert!(decode(&[2, 0, 0, 0, 0]).is_err());
        assert!(!decode(&[0, 0, 0, 0, 0]).unwrap().0);
    }

    #[test]
    fn replay_preserves_repeated_attempts_and_rejects_malformed_tails_before_writing() {
        let mut frame = vec![0];
        let expected = [-33, 7, 21, 2, -33, 7, 21, 2, -33, 7, 21, 17];
        for value in [3_i32].into_iter().chain(expected).chain([2, 4]) {
            frame.extend(value.to_be_bytes());
        }
        frame.extend([10, 0, 0, 0]);
        let mut rows = [0; 12];
        assert_eq!(unpack(&frame, &mut rows), 0);
        assert_eq!(rows, expected);
        frame[0] = 1;
        assert_eq!(unpack(&frame, &mut rows), 1);
        assert_eq!(rows, expected);
        assert_eq!(unpack(&frame, &mut rows[1..]), -1);
        assert_eq!(unpack(&[2], &mut rows), 2);
        assert_eq!(unpack(&[0; 5], &mut []), 0);
        frame.pop();
        assert_eq!(unpack(&frame, &mut rows), -1);
        assert_eq!(rows, expected);
    }

    #[test]
    fn accept_full_write_window_and_bound_counts_before_allocating() {
        let mut frame = vec![1];
        frame.extend(65_536_i32.to_be_bytes());
        frame.resize(5 + 16 * 65_536, 0);
        let (success, rows) = decode(&frame).unwrap();
        assert!(success);
        assert_eq!(rows.len(), 65_536);
        let mut output = vec![1; 65_536 * 4];
        assert_eq!(unpack(&frame, &mut output), 1);
        assert!(output.iter().all(|&v| v == 0));
        frame.extend([0; 16]);
        frame[4] = 1;
        assert!(decode(&frame).is_err());
    }
}
