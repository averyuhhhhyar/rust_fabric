// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! FileNameDateTimeParser. Preserve civil fields until the host applies its
//! default ZoneId, including the zone's daylight-saving rules.
use std::time::SystemTime;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SnapshotDate {
    /// Year, month, day, hour, minute and second in the host's local zone.
    Local([u16; 6]),
    /// A real filesystem or extended ZIP timestamp.
    Modified(SystemTime),
}

fn number(input: &mut &[u8], limit: usize) -> Option<u16> {
    let count = input
        .iter()
        .take(limit)
        .take_while(|b| b.is_ascii_digit())
        .count();
    if count == 0 {
        return None;
    }
    let (digits, tail) = input.split_at(count);
    *input = tail;
    Some(
        digits
            .iter()
            .fold(0, |total, &digit| total * 10 + u16::from(digit - b'0')),
    )
}
fn separator(input: &mut &[u8], allow_t: bool) -> Option<()> {
    let (&c, tail) = input.split_first()?;
    if matches!(c, b' ' | b'-' | b'_' | b':') || allow_t && c == b'T' {
        *input = tail;
        Some(())
    } else {
        None
    }
}

fn time(mut input: &[u8]) -> Option<[u16; 3]> {
    separator(&mut input, true)?;
    let hour = number(&mut input, 2)?;
    separator(&mut input, false)?;
    let minute = number(&mut input, 2)?;
    separator(&mut input, false)?;
    Some([hour, minute, number(&mut input, 2)?])
}

/// Name parsers select the last matching component before validating the
/// date. Java's ZonedDateTime reports invalid fields to that API's caller.
pub(super) fn fields(name: &str) -> Option<[u16; 6]> {
    let mut input = name.as_bytes();
    if !input.get(..4)?.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let year = number(&mut input, 4)?;
    separator(&mut input, false)?;
    let month = number(&mut input, 2)?;
    separator(&mut input, false)?;
    let day = number(&mut input, 2)?;
    let [hour, minute, second] = time(input).unwrap_or_default();
    Some([year, month, day, hour, minute, second])
}

pub(super) fn from_name(name: &str) -> Option<SnapshotDate> {
    let parts @ [year, month, day, hour, minute, second] = fields(name)?;
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year.is_multiple_of(400) || year.is_multiple_of(4) && !year.is_multiple_of(100) => 29,
        2 => 28,
        _ => return None,
    };
    (day != 0 && day <= days && hour < 24 && minute < 60 && second < 60)
        .then_some(SnapshotDate::Local(parts))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_accept_the_java_separators_and_validate_the_calendar() {
        assert_eq!(
            from_name("2018-1-01T12_00_00.zip"),
            Some(SnapshotDate::Local([2018, 1, 1, 12, 0, 0]))
        );
        assert_eq!(
            from_name("2000 02:29 1-2:3 with suffix"),
            Some(SnapshotDate::Local([2000, 2, 29, 1, 2, 3]))
        );
        assert_eq!(
            from_name("2026_12_26"),
            Some(SnapshotDate::Local([2026, 12, 26, 0, 0, 0]))
        );
        for name in [
            "19-1-1",
            "abcd-01-01",
            "2001-2-29",
            "1900-02-29",
            "2026-02-30",
            "2026-12-31T24:00:00",
        ] {
            assert_eq!(from_name(name), None);
        }
    }
}
