// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Backup dates use the JVM default zone while command dates use the session
//! zone. Keep file times at their original precision before ordering the two.
use crate::{
    Error, Result,
    world::snapshot::experimental::fs::{SnapshotDate, SnapshotInfo},
};
use fabric::{java::Java, server::commands::Context};
use std::{fmt::Write, time::SystemTime};

#[fabric::java_method(class = "dev.rustfabric.worldedit.SnapshotTime", name = "toEpoch")]
fn to_epoch(java: &mut Java, fields: &str) -> fabric::Result<String> {}

#[fabric::java_method(class = "dev.rustfabric.worldedit.SnapshotTime", name = "boundary")]
fn boundary(java: &mut Java, timezone: &str, query: &str) -> fabric::Result<String> {}

#[derive(Debug, PartialOrd, Ord, PartialEq, Eq, Copy, Clone)]
pub(super) struct Timestamp(i128);

impl Timestamp {
    pub(super) fn seconds(self) -> Result<i64> {
        i64::try_from(self.0.div_euclid(1_000_000_000)).map_err(|_| malformed())
    }

    // Refuse out-of-range dates rather than changing the requested
    // predicate through an overflowing signed Anvil timestamp.
    pub(super) fn epoch_seconds(self) -> Result<i32> {
        i32::try_from(self.0.div_euclid(1_000_000_000))
            .map_err(|_| Error::message("Date is outside the signed Anvil timestamp range."))
    }

    fn parse(input: &str) -> Result<Self> {
        input
            .parse::<i64>()
            .map(|seconds| Self(i128::from(seconds) * 1_000_000_000))
            .map_err(|_| malformed())
    }
    fn from_file(time: SystemTime) -> Self {
        Self(match time.duration_since(SystemTime::UNIX_EPOCH) {
            Ok(duration) => duration.as_nanos() as i128,
            Err(err) => -(err.duration().as_nanos() as i128),
        })
    }
}

fn malformed() -> Error {
    Error::message("Invalid timestamp from JVM.")
}

pub(super) fn parse(source: &mut Context, raw: &str, label: &str) -> Result<(Timestamp, String)> {
    let Some(query) = super::query::parse(raw) else {
        return Err(Error::bad_value(
            label,
            format!("Not a date: {raw}"),
            "any date",
        ));
    };
    let identity = source.player_id()?.unwrap_or_default();
    let timezone = crate::local_session::zone::current(&identity);
    let result = source.with_java(|java| boundary(java, &timezone, &query))?;
    if result.is_empty() {
        return Err(Error::bad_value(
            label,
            format!("Not a date: {raw}"),
            "any date",
        ));
    }
    let (seconds, formatted) = result.split_once('\n').ok_or_else(malformed)?;
    Ok((Timestamp::parse(seconds)?, formatted.to_owned()))
}

pub(super) fn newest_first(
    source: &mut Context,
    entries: Vec<SnapshotInfo>,
) -> Result<Vec<(Timestamp, SnapshotInfo)>> {
    sorted(entries, |fields| {
        Ok(source.with_java(|java| to_epoch(java, fields))?)
    })
}

fn sorted(
    entries: Vec<SnapshotInfo>,
    resolve: impl FnOnce(&str) -> Result<String>,
) -> Result<Vec<(Timestamp, SnapshotInfo)>> {
    // Dates embedded in directory names come from an already validated
    // calendar. Resolve the whole listing through a single Java call.
    let mut fields = String::new();
    for info in &entries {
        if let SnapshotDate::Local(values) = info.date {
            for n in values {
                write!(&mut fields, "{n} ").expect("formatting into String");
            }
        }
    }
    let resolved = if fields.is_empty() {
        String::new()
    } else {
        resolve(&fields)?
    };
    let mut local = resolved.lines();
    let mut times = Vec::with_capacity(entries.len());
    for info in entries {
        let at = match info.date {
            SnapshotDate::Modified(time) => Timestamp::from_file(time),
            SnapshotDate::Local(_) => Timestamp::parse(local.next().ok_or_else(malformed)?)?,
        };
        times.push((at, info));
    }
    if local.next().is_some() {
        return Err(malformed());
    }
    times.sort_by_key(|item| std::cmp::Reverse(item.0));
    Ok(times)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    fn info(name: &str, date: SnapshotDate) -> SnapshotInfo {
        SnapshotInfo {
            id: name.to_owned(),
            date,
        }
    }
    #[test]
    fn deletion_dates_reject_signed_overflow() {
        for value in [i32::MIN, -1, 0, i32::MAX] {
            assert_eq!(
                Timestamp::parse(&value.to_string())
                    .unwrap()
                    .epoch_seconds()
                    .unwrap(),
                value
            );
        }
        for value in ["-2147483649", "2147483648"] {
            assert!(Timestamp::parse(value).unwrap().epoch_seconds().is_err());
        }
    }
    #[test]
    fn mixed_listing_preserves_subseconds_stable_ties_and_one_resolution() {
        let date = SnapshotDate::Local([1970, 1, 1, 0, 0, 0]);
        let at = SystemTime::UNIX_EPOCH;
        let mixed = vec![
            info("a", date),
            info(
                "before",
                SnapshotDate::Modified(at - Duration::from_nanos(1)),
            ),
            info(
                "after",
                SnapshotDate::Modified(at + Duration::from_nanos(1)),
            ),
            info("b", date),
        ];
        let output = sorted(mixed, |input| {
            assert_eq!(input, "1970 1 1 0 0 0 1970 1 1 0 0 0 ");
            Ok("0\n0\n".into())
        })
        .unwrap();
        assert_eq!(
            output.iter().map(|v| v.1.id.as_str()).collect::<Vec<_>>(),
            ["after", "a", "b", "before"]
        );
    }
    #[test]
    fn file_times_skip_jvm_and_response_lengths_are_exact() {
        let date = SnapshotDate::Local([2000, 1, 1, 3, 0, 0]);
        let file = info("file", SnapshotDate::Modified(SystemTime::UNIX_EPOCH));
        assert_eq!(
            sorted(vec![file], |_| panic!("unneeded Java call")).unwrap()[0].0,
            Timestamp(0)
        );
        for invalid in ["", "1\n2\n", "x\n"] {
            assert!(sorted(vec![info("y2k", date)], |_| Ok(invalid.into())).is_err());
        }
    }
}
