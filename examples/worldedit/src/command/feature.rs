// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! GenerationCommands feature placement. Java supplies a bounded, owned
//! plan. Only the normal edit session can apply it or create an undo entry.
use super::{Arguments, Call, Point, Result};
use crate::{Error, edit_session::EditSession};
use fabric::server::blocks::StateId;
use fabric::{
    java::{JObject, Java},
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
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;Ljava/lang/String;Ljava/lang/String;III)Ljava/lang/String;"
)]
fn generate(
    java: &mut Java,
    level: &JObject<'_>,
    kind: &str,
    key: &str,
    x: i32,
    y: i32,
    z: i32,
) -> fabric::Result<String> {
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

fn decode(row: &str) -> Result<Change> {
    let mut fields = row.split(' ');
    let mut number = || {
        fields
            .next()
            .and_then(|s| s.parse::<i32>().ok())
            .ok_or_else(invalid)
    };
    let at = Point::new(number()?, number()?, number()?);
    let block = StateId::from_raw(number()?).ok_or_else(invalid)?;
    let tag = if let Some(hex) = fields.next() {
        if fields.next().is_some()
            || !hex.is_ascii()
            || hex.is_empty()
            || !hex.len().is_multiple_of(2)
        {
            return Err(invalid());
        }
        let bytes = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| invalid()))
            .collect::<Result<Vec<_>>>()?;
        Some(Arc::from(bytes))
    } else {
        None
    };
    Ok(Change { at, block, tag })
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
        generate(java, level, kind.key(), key, point.x, point.y, point.z)
    })?;
    let mut lines = data.lines();
    let success = match lines.next() {
        Some("1") => true,
        Some("0") => false,
        Some("unsupported") => {
            return Err(Error::message(
                "This generator requires unsupported world access.",
            ));
        }
        _ => return Err(invalid()),
    };
    let writes = lines.map(decode).collect::<Result<Vec<_>>>()?;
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
        let change = decode("-21 -1 7 5 0a000000").unwrap();
        assert_eq!(change.at, Point::new(-21, -1, 7));
        assert_eq!(change.block.raw(), 5);
        assert_eq!(change.tag.as_deref(), Some(&[10, 0, 0, 0][..]));
        for row in ["-1", "0 0 0 -1", "0 0 0 1 f", "0 0 0 1 é", "0 0 0 1 00 00"] {
            assert!(decode(row).is_err());
        }
    }
}
