// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! SnapshotCommands. Only decoded, relative ids enter a session. Opening an
//! archive or a region file is scoped to the command using it.
mod legacy;
mod query;
mod time;

use super::{
    Arguments, Call,
    arguments::integer,
    feedback::{ACCENT, PRIMARY, rich},
    pagination::Page,
};
use crate::{
    Error, Result,
    internal::command::escape,
    settings,
    world::snapshot::experimental::fs::{FileSystemSnapshotDatabase, Snapshot, SnapshotInfo},
};
use fabric::server::chat::Click;
use time::Timestamp;

pub(super) fn before_epoch(call: &mut Call, raw: &str) -> Result<i32> {
    let (time, _) = time::parse(call.source, raw, "[-o <beforeTime>]")?;
    time.epoch_seconds()
}

const UNCONFIGURED: &str = "Snapshot/backup restore is not configured.";
const UNAVAILABLE: &str = "That snapshot does not exist or is not available.";

struct Repository {
    database: FileSystemSnapshotDatabase,
    world: String,
    legacy: bool,
}

fn io_error(error: std::io::Error) -> Error {
    eprintln!("RustEdit snapshot read failed: {error}");
    Error::message(UNAVAILABLE)
}

impl Repository {
    fn open(call: &mut Call) -> Result<Self> {
        call.require_world()?;
        let options = settings::load(call.source)?;
        if options.snapshot_dir.is_empty() {
            return Err(Error::message(UNCONFIGURED));
        }
        // This location comes only from the server owner's properties.
        // Snapshot names from commands are always resolved below that root.
        let legacy = !options.experimental_snapshots;
        let database = if legacy {
            legacy::open(&options.snapshot_dir)
        } else {
            std::fs::create_dir_all(&options.snapshot_dir)
                .and_then(|()| FileSystemSnapshotDatabase::new(&options.snapshot_dir))
        }
        .map_err(|err| {
            eprintln!("RustEdit could not open snapshot database: {err}");
            Error::message(UNCONFIGURED)
        })?;
        let current = call.source.dimension()?;
        let world = call
            .source
            .levels()?
            .into_iter()
            .find(|level| level.dimension == current)
            .ok_or_else(|| Error::message(super::NEED_WORLD))?
            .name;
        Ok(Self {
            database,
            world,
            legacy,
        })
    }

    fn all(&self, call: &mut Call) -> Result<Vec<(Timestamp, SnapshotInfo)>> {
        let entries = self
            .database
            .get_snapshot_infos(&self.world)
            .map_err(io_error)?;
        time::newest_first(call.source, entries)
    }

    fn read(&self, id: &str) -> Result<Snapshot> {
        self.database
            .get_snapshot(id)
            .map_err(io_error)?
            .ok_or_else(|| Error::message(UNAVAILABLE))
    }

    fn none(&self) -> Error {
        Error::message(format!(
            "No snapshots were found for world '{}'.",
            self.world
        ))
    }
}

pub(super) fn list(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let number = args
        .option('p')
        .map_or(Ok(1), |s| integer(s, "[-p <page>]"))?;
    args.finish()?;
    let repo = Repository::open(call)?;
    let entries = if repo.legacy {
        legacy::list(&repo, call)?
    } else {
        repo.all(call)?
            .into_iter()
            .map(|(_, info)| info.id)
            .collect()
    };
    if entries.is_empty() {
        return Err(repo.none());
    }
    let page = Page::snapshots(number, entries.len())?;
    let selected = page
        .range()
        .map(|index| {
            let name = entries[index].as_str();
            (
                format!("{}. ", index + 1),
                name,
                format!("/snap use {}", escape(name)),
            )
        })
        .collect::<Vec<_>>();
    let rows = selected.iter().map(|(n, name, command)| {
        [
            rich(n, ACCENT),
            rich(name, PRIMARY)
                .hover("Click to use", None)
                .click(Click::Run(command)),
        ]
    });
    page.reply(
        call,
        &format!("Snapshots for: {}", repo.world),
        "/snap list -p %page%",
        rows,
    )
}

fn remember(call: &mut Call, info: Option<SnapshotInfo>) -> Result<()> {
    let identity = call.source.player_id()?.unwrap_or_default();
    crate::local_session::snapshot::choose(&identity, info)
}
fn choose(call: &mut Call, info: SnapshotInfo) -> Result<()> {
    call.info(format!("Snapshot set to: {}", info.id))?;
    remember(call, Some(info))
}

/// The filesystem database accepts unqualified names and its own scheme
/// only. Preserve literal spaces and percent signs in unqualified names.
fn database_id(raw: &str) -> Result<&str> {
    let id = if raw.contains("://") {
        raw.strip_prefix("snapfs://")
            .ok_or_else(|| Error::message(UNAVAILABLE))?
    } else {
        raw
    };
    Ok(id.trim_start_matches('/'))
}

pub(super) fn use_name(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let name = args.required("<name>")?;
    args.finish()?;
    let repo = Repository::open(call)?;
    if repo.legacy {
        return legacy::use_name(&repo, call, name);
    }
    if name.eq_ignore_ascii_case("latest") {
        if repo
            .database
            .get_snapshot_infos(&repo.world)
            .map_err(io_error)?
            .is_empty()
        {
            return Err(Error::message("No snapshots were found for this world."));
        }
        remember(call, None)?;
        call.info("Now using newest snapshot.")
    } else {
        let id = database_id(name)?;
        let snapshot = repo.read(id)?;
        remember(call, Some(snapshot.info().clone()))?;
        call.info(format!("Snapshot set to: {name}"))
    }
}

pub(super) fn select(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let index = integer(args.required("<index>")?, "<index>")?;
    args.finish()?;
    let repo = Repository::open(call)?;
    if index < 1 {
        return Err(Error::message(
            "Invalid index, must be greater than or equal to 1.",
        ));
    }
    if repo.legacy {
        return legacy::select(&repo, call, index as usize);
    }
    let entries = repo.all(call)?;
    let total = entries.len();
    let (_, id) = entries
        .into_iter()
        .nth(index as usize - 1)
        .ok_or_else(|| Error::message(format!("Invalid index, must be between 1 and {total}.")))?;
    choose(call, id)
}

pub(super) fn by_date(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let raw = args.required("<date>")?;
    args.finish()?;
    let (limit, display) = time::parse(call.source, raw, "<date>")?;
    let repo = Repository::open(call)?;
    if repo.legacy {
        return legacy::by_date(&repo, call, limit.seconds()?, &display);
    }
    let mut entries = repo.all(call)?.into_iter();
    // Strict comparison. The after case traverses the list oldest first.
    let choice = match call.literal {
        "before" => entries.find(|&(at, _)| at < limit),
        _ => entries.rfind(|&(at, _)| at > limit),
    };
    let (_, name) = choice.ok_or_else(|| {
        Error::message(format!(
            "Couldn't find a snapshot {} {display}.",
            call.literal
        ))
    })?;
    choose(call, name)
}

pub(super) fn restore(call: &mut Call, args: &mut Arguments) -> Result<()> {
    use crate::world::snapshot::experimental::restore::Restore;
    let request = args.next();
    args.finish()?;
    let repo = Repository::open(call)?;
    let region = call.selection()?;
    let mut snapshot = if repo.legacy {
        legacy::restore(&repo, call, request)?
    } else if let Some(name) = request {
        repo.read(database_id(name)?)?
    } else if let Some(current) =
        crate::local_session::snapshot::id(&call.source.player_id()?.unwrap_or_default())
    {
        repo.read(&current)?
    } else {
        let newest = repo
            .all(call)?
            .into_iter()
            .next()
            .ok_or_else(|| repo.none())?;
        repo.read(&newest.1.id)?
    };
    call.info(format!(
        "Snapshot '{}' loaded; now restoring...",
        snapshot.info().id
    ))?;
    let mut summary = Restore::default();
    call.edit(|session| summary.apply(session, region, &mut snapshot))?;
    if summary.loaded != 0 {
        return call.info(format!(
            "Restored; {} missing chunks and {} other errors.",
            summary.missing, summary.errors
        ));
    }
    if summary.missing != 0 {
        return Err(Error::message("Chunks were not present in snapshot."));
    }
    if let Some(message) = summary.last_error {
        call.source.reply(
            "Errors prevented any blocks from being restored.",
            super::feedback::ERROR,
        )?;
        return Err(Error::message(format!("Last error: {message}")));
    }
    Err(Error::message("No chunks could be loaded. (Bad archive?)"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_preserve_literal_escapes_and_reject_unknown_schemes() {
        assert_eq!(
            database_id("///backup one/world").unwrap(),
            "backup one/world"
        );
        assert_eq!(database_id("snapfs:///local/world").unwrap(), "local/world");
        assert_eq!(
            database_id("archive%2Fsnapshot").unwrap(),
            "archive%2Fsnapshot"
        );
        assert!(database_id("file:///world").is_err());
    }
}

#[fabric::java_method(class = "dev.rustfabric.worldedit.SnapshotTime", name = "zone")]
fn zone(java: &mut fabric::java::Java, name: &str) -> fabric::Result<String> {}

pub(super) fn timezone(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let name = args.required("<timezone>")?;
    args.finish()?;
    let result = call.source.with_java(|java| zone(java, name))?;
    let (display, now) = result
        .split_once('\n')
        .ok_or_else(|| Error::message("Invalid timezone"))?;
    let identity = call.source.player_id()?.unwrap_or_default();
    crate::local_session::zone::publish(&identity, name)?;
    call.info(format!("Timezone set for this session to: {display}"))?;
    call.info(format!("The current time in that timezone is: {now}"))
}
