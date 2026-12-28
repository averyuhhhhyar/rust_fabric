// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Preserve the repository's File filters, Calendar parsers and inclusive
//! comparisons. Only one bounded listing or chosen name crosses to Rust.
use super::{
    Call, Error, FileSystemSnapshotDatabase, Repository, Result, Snapshot, UNAVAILABLE, io_error,
};
use crate::{
    local_session::{snapshot, zone},
    world::snapshot::experimental::fs::MAX_PATH,
};
use std::{io, path::Component};

const EMPTY: &str = "No snapshots were found. See console for details.";
fn unavailable() -> Error {
    Error::message(UNAVAILABLE)
}

pub(super) fn open(root: &str) -> io::Result<FileSystemSnapshotDatabase> {
    let path = std::path::absolute(root)?;
    if path.components().any(|c| c == Component::ParentDir) || path.canonicalize()? != path {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid snapshot root",
        ));
    }
    FileSystemSnapshotDatabase::new(path)
}

#[fabric::java_method(class = "dev.rustfabric.worldedit.LegacySnapshots", name = "resolve")]
fn resolve(
    java: &mut fabric::java::Java,
    root: &str,
    world: &str,
    action: &str,
    name: &str,
    zone: &str,
    seconds: i64,
) -> fabric::Result<String> {
}

fn valid(id: &str) -> bool {
    id.len() <= MAX_PATH
        && !id.contains(['\\', ':', '\0', '\t', '\n', '\r'])
        && id.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

fn decode(reply: &str, action: &str, name: &str) -> Result<Vec<String>> {
    if reply == "missing" {
        return Err(Error::message("No snapshots were found for this world."));
    }
    let rows = reply.strip_prefix("ok\n").ok_or_else(unavailable)?;
    if rows.len() > 16 << 20 || !reply.ends_with('\n') {
        return Err(unavailable());
    }
    let mut ids = Vec::new();
    for line in rows.split_terminator('\n') {
        let (time, id) = line.split_once('\t').ok_or_else(unavailable)?;
        if ids.len() >= 65_536
            || (!ids.is_empty() && action != "list")
            || !valid(id)
            || (!time.is_empty() && time.parse::<i64>().is_err())
            || (action == "name" && id != name)
        {
            return Err(unavailable());
        }
        ids.push(id.to_owned());
    }
    Ok(ids)
}

fn query(
    repo: &Repository,
    call: &mut Call,
    action: &str,
    name: &str,
    seconds: i64,
) -> Result<Vec<String>> {
    let root = repo.database.root().to_str().ok_or_else(unavailable)?;
    if !valid(&repo.world) || repo.world.contains('/') || (action == "name" && !valid(name)) {
        return Err(unavailable());
    }
    let identity = call.source.player_id()?.unwrap_or_default();
    let timezone = zone::current(&identity);
    let reply = call
        .source
        .with_java(|java| resolve(java, root, &repo.world, action, name, &timezone, seconds))?;
    decode(&reply, action, name)
}

fn remember(repo: &Repository, call: &mut Call, id: Option<String>) -> Result<()> {
    let message = match &id {
        Some(name) => format!("Snapshot set to: {name}"),
        None => "Now using newest snapshot.".to_owned(),
    };
    let key = call.source.player_id()?.unwrap_or_default();
    snapshot::choose_legacy(&key, repo.database.root(), id)?;
    call.info(message)
}

pub(super) fn list(repo: &Repository, call: &mut Call) -> Result<Vec<String>> {
    let ids = query(repo, call, "list", "", 0)?;
    if ids.is_empty() {
        return Err(Error::message(EMPTY));
    }
    Ok(ids)
}

pub(super) fn select(repo: &Repository, call: &mut Call, index: usize) -> Result<()> {
    let ids = query(repo, call, "list", "", 0)?;
    let total = ids.len();
    let id = ids
        .into_iter()
        .nth(index - 1)
        .ok_or_else(|| Error::message(format!("Invalid index, must be between 1 and {total}.")))?;
    remember(repo, call, Some(id))
}

pub(super) fn by_date(
    repo: &Repository,
    call: &mut Call,
    seconds: i64,
    display: &str,
) -> Result<()> {
    let action = call.literal;
    let id = query(repo, call, action, "", seconds)?
        .pop()
        .ok_or_else(|| Error::message(format!("Couldn't find a snapshot {action} {display}.")))?;
    remember(repo, call, Some(id))
}

fn named(repo: &Repository, call: &mut Call, name: &str) -> Result<String> {
    query(repo, call, "name", name, 0)?
        .pop()
        .ok_or_else(unavailable)
}

pub(super) fn use_name(repo: &Repository, call: &mut Call, name: &str) -> Result<()> {
    let id = if name.eq_ignore_ascii_case("latest") {
        if query(repo, call, "latest", "", 0)?.is_empty() {
            return Err(Error::message("No snapshots were found."));
        }
        None
    } else {
        Some(named(repo, call, name)?)
    };
    remember(repo, call, id)
}

pub(super) fn restore(
    repo: &Repository,
    call: &mut Call,
    request: Option<&str>,
) -> Result<Snapshot> {
    let key = call.source.player_id()?.unwrap_or_default();
    let id = if let Some(name) = request {
        named(repo, call, name)?
    } else if let Some(name) = snapshot::legacy_id(&key, repo.database.root())? {
        named(repo, call, &name)?
    } else {
        query(repo, call, "latest", "", 0)?
            .pop()
            .ok_or_else(|| Error::message(EMPTY))?
    };
    let lower = id.to_ascii_lowercase();
    if [".tar", ".tar.gz", ".tar.bz2"]
        .iter()
        .any(|ext| lower.ends_with(ext))
    {
        return Err(Error::message(
            "Failed to load snapshot: TrueZIP is required for .tar support",
        ));
    }
    repo.database
        .legacy_snapshot(&id, &repo.world)
        .map_err(io_error)?
        .ok_or_else(unavailable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repository_keeps_order_and_checks_each_name_and_row() {
        let reply = "ok\n-1\tworld/two\n-1\told backups/One.ZIP\n";
        assert_eq!(
            decode(reply, "list", "").unwrap(),
            ["world/two", "old backups/One.ZIP"]
        );
        assert_eq!(
            decode("ok\n\tworld/a\n", "name", "world/a").unwrap(),
            ["world/a"]
        );
        assert!(decode("ok\n", "before", "").unwrap().is_empty());
        assert!(decode("ok\n\tworld/a\n", "name", "world/b").is_err());
        assert!(decode(reply, "after", "").is_err());
        for raw in [
            "invalid",
            "missing",
            "ok",
            "ok\nbad\n",
            "ok\n\t\n",
            "ok\n1\ta",
            "ok\nx\tbad\n",
            "ok\n1\tx\tb\n",
            "ok\n1\tx\r\n",
            "ok\n\t../x\n",
            "ok\n1\ty\n\n",
        ] {
            assert!(decode(raw, "list", "").is_err(), "{raw:?}");
        }
        for raw in [
            "",
            "a/..",
            "./a",
            "/a",
            "a//b",
            "b/",
            "a\\b",
            "a\0b",
            "C:/a",
            "snapfs://a",
        ] {
            assert!(!valid(raw));
        }
        assert!(valid(&"a".repeat(MAX_PATH)));
        assert!(!valid(&"a".repeat(MAX_PATH + 1)));
        let mut reply = format!("ok\n{}", "0\tx\n".repeat(65_536));
        assert_eq!(decode(&reply, "list", "").unwrap().len(), 65_536);
        reply.push_str("0\ty\n");
        assert!(decode(&reply, "list", "").is_err());
    }

    #[test]
    fn legacy_root_must_already_exist_and_be_direct() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("backups");
        assert!(open(path.to_str().unwrap()).is_err());
        assert!(!path.exists());
        std::fs::create_dir(&path).unwrap();
        assert_eq!(open(path.to_str().unwrap()).unwrap().root(), path);
        assert!(open(path.join("../backups").to_str().unwrap()).is_err());
        #[cfg(unix)]
        {
            let alias = dir.path().join("alias");
            std::os::unix::fs::symlink(&path, &alias).unwrap();
            assert!(open(alias.to_str().unwrap()).is_err());
        }
    }
}
