// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! The session owns only a choice, never an open database or snapshot.
//! Restore resolves that choice again under the server-configured root.

use super::{SESSIONS, write};
use crate::{
    Error, Result,
    world::snapshot::experimental::fs::{MAX_PATH, SnapshotInfo, write_info},
};

#[derive(Default)]
pub(super) struct Selection {
    generation: i64,
    choice: Choice,
    // LegacySnapshotCommands uses its own LocalSession field. The configured
    // repository is part of that choice, not supplied by the next command.
    legacy: Option<(std::path::PathBuf, String)>,
}

#[derive(Default)]
enum Choice {
    #[default]
    Latest,
    // Unsupported provider or invalid ID is deliberately *not* "latest".
    Explicit(String),
    Command(SnapshotInfo),
}

fn selection<T>(key: &str, f: impl FnOnce(&Selection) -> T) -> Option<T> {
    SESSIONS.with_borrow(|all| all.get(key).map(|actor| f(&actor.policy.snapshot.borrow())))
}

pub(crate) fn id(key: &str) -> Option<String> {
    selection(key, |selected| match &selected.choice {
        Choice::Latest => None,
        Choice::Explicit(id) => Some(id.clone()),
        Choice::Command(info) => Some(info.id.clone()),
    })
    .flatten()
}

pub(crate) fn legacy_id(key: &str, root: &std::path::Path) -> Result<Option<String>> {
    selection(key, |selected| match &selected.legacy {
        None => Ok(None),
        Some((base, id)) if base == root => Ok(Some(id.clone())),
        Some(_) => Err(Error::message(
            "That snapshot does not exist or is not available.",
        )),
    })
    .ok_or_else(|| Error::message("The edit session has closed."))?
}

pub(crate) fn choose_legacy(key: &str, root: &std::path::Path, id: Option<String>) -> Result<()> {
    SESSIONS.with_borrow(|all| {
        let entry = all
            .get(key)
            .ok_or_else(|| Error::message("The edit session has closed."))?;
        entry.policy.snapshot.borrow_mut().legacy = id.map(|id| (root.to_owned(), id));
        Ok(())
    })
}

pub(crate) fn choose(key: &str, info: Option<SnapshotInfo>) -> Result<()> {
    SESSIONS.with_borrow(|all| {
        let entry = all
            .get(key)
            .ok_or_else(|| Error::message("The edit session has closed."))?;
        let mut selected = entry.policy.snapshot.borrow_mut();
        selected.choice = match info {
            Some(info) => {
                if info.id.is_empty() || info.id.len() > MAX_PATH {
                    return Err(Error::message("Invalid snapshot identifier."));
                }
                selected.generation = selected
                    .generation
                    .checked_add(1)
                    .ok_or_else(|| Error::message("Too many snapshot selections."))?;
                Choice::Command(info)
            }
            None => Choice::Latest,
        };
        Ok(())
    })
}

// Java owns the exact object supplied by a plugin. Only the decoded URI
// component is used for a restore. Never grant it a new filesystem root.
#[fabric::java_export(class = "dev.rustfabric.worldedit.SessionSnapshots", abi = "panama")]
fn assign(identity: &[u8], latest: bool, name: &[u8]) -> bool {
    let Ok(key) = str::from_utf8(identity) else {
        return false;
    };
    if key.is_empty() || name.len() > MAX_PATH {
        return false;
    }
    let Ok(id) = str::from_utf8(name) else {
        return false;
    };
    write(key, 0, |policy| {
        policy.snapshot.borrow_mut().choice = if latest {
            Choice::Latest
        } else {
            Choice::Explicit(id.to_owned())
        };
    }) == 0
}

// 0 clears, -1 keeps the JVM object, -2 indicates an encoding failure.
// A negative byte count requests one exact buffer. An unchanged positive
// generation has no payload. Reuse the database index record on a change.
#[fabric::java_export(class = "dev.rustfabric.worldedit.SessionSnapshots", abi = "panama")]
fn current(identity: &[u8], seen: i64, output: &mut [u8]) -> i64 {
    let Ok(key) = str::from_utf8(identity) else {
        return -2;
    };
    if key.is_empty() {
        return -2;
    }
    selection(key, |selected| {
        let info = match &selected.choice {
            Choice::Latest => return 0,
            Choice::Explicit(_) => return -1,
            Choice::Command(info) => info,
        };
        if seen != selected.generation {
            let bytes = 17 + info.id.len();
            if output.len() < bytes {
                return -(bytes as i64);
            }
            let mut dst = output;
            if write_info(info, &mut dst).is_err() {
                return -2;
            }
        }
        selected.generation
    })
    .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        local_session::{clear, existing, for_actor},
        world::snapshot::experimental::fs::SnapshotDate,
    };
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn command_metadata_is_exact_and_explicit_missing_never_means_latest() {
        clear();
        let key = b"a";
        assert_eq!(current(key, 0, &mut []), 0);
        assert!(existing("a").is_none());
        assert!(assign(key, false, b""));
        assert_eq!(id("a").as_deref(), Some(""));
        assert_eq!(current(key, 0, &mut []), -1);
        assert!(assign(key, false, "backup/雪%2F".as_bytes()));
        let owner = for_actor("a".into());
        let mut actor = owner.borrow_mut();
        actor.in_world("world".into());
        assert_eq!(id("a").as_deref(), Some("backup/雪%2F"));
        assert!(!assign(key, true, b""));
        assert!(id("b").is_none());
        let info = SnapshotInfo {
            id: "folder".into(),
            date: SnapshotDate::Modified(UNIX_EPOCH - Duration::from_nanos(1)),
        };
        choose("a", Some(info.clone())).unwrap();
        actor.in_world("nether".into());
        assert_eq!(id("a").as_deref(), Some("folder"));
        let mut short = [42; 22];
        assert_eq!(current(key, 0, &mut short), -23);
        assert_eq!(short, [42; 22]);
        let mut output = [0; 23];
        let seen = current(key, 0, &mut output);
        assert!(seen > 0);
        assert_eq!(&output[4..10], b"folder");
        assert_eq!(output[10], 1);
        assert_eq!(&output[11..19], &(-1i64).to_be_bytes());
        assert_eq!(&output[19..], &999_999_999u32.to_be_bytes());
        assert_eq!(current(key, seen, &mut []), seen);
        choose("a", Some(info)).unwrap();
        assert_eq!(current(key, seen, &mut []), -23);
        choose("a", None).unwrap();
        assert!(id("a").is_none());
        drop(actor);
        assert!(assign(key, false, b"other"));
        super::super::reorder(key, -1);
        assert_eq!(current(key, seen, &mut []), 0);
        clear();
    }
}

#[cfg(test)]
mod legacy_tests {
    use super::*;
    use crate::local_session::{clear, for_actor};
    use std::path::Path;

    #[test]
    fn selected_root_legacy_and_experimental_are_independent() {
        clear();
        let root = Path::new("backups");
        assert!(legacy_id("p", root).is_err());
        assert!(assign(b"p", false, b"experimental"));
        let owner = for_actor("p".into());
        let mut actor = owner.borrow_mut();
        actor.in_world("a".into());
        choose_legacy("p", root, Some("old".into())).unwrap();
        let _other = for_actor("q".into());
        assert_eq!(legacy_id("q", root).unwrap(), None);
        actor.in_world("b".into());
        assert!(legacy_id("p", Path::new("elsewhere")).is_err());
        assert_eq!(legacy_id("p", root).unwrap().as_deref(), Some("old"));
        assert_eq!(id("p").as_deref(), Some("experimental"));
        choose("p", None).unwrap();
        assert_eq!(legacy_id("p", root).unwrap().as_deref(), Some("old"));
        choose_legacy("p", root, None).unwrap();
        assert_eq!(legacy_id("p", root).unwrap(), None);
        drop(actor);
        clear();
    }
}
