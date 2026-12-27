// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! LocalSession.detectDate returns the beginning of JChronic's guessed span.
//! Produce calendar fields and offsets in Rust. The JVM resolves them in
//! the session timezone, including gaps and overlaps at DST transitions.

fn integer(input: &str) -> Option<i32> {
    if input.bytes().all(|c| c.is_ascii_digit()) {
        input.parse().ok()
    } else {
        None
    }
}

fn pair(input: &str) -> Option<i32> {
    (input.len() <= 2).then(|| integer(input))?
}

fn day(input: &str) -> Option<[i32; 3]> {
    let mut parts = input.split(['-', '/']);
    let first = parts.next()?;
    let middle = pair(parts.next()?)?;
    let last = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let fields = if first.len() == 4 {
        [integer(first)?, middle, pair(last)?]
    } else if last.len() == 4 {
        [integer(last)?, pair(first)?, middle]
    } else {
        return None;
    };
    let [year, month, date] = fields;
    (year > 1900 && month <= 12 && date <= 31).then_some(fields)
}

fn clock(input: &str, dated: bool) -> Option<i32> {
    let meridiem = input
        .strip_suffix("pm")
        .map(|s| (s, 12))
        .or_else(|| input.strip_suffix("am").map(|s| (s, 0)));
    let raw = meridiem.map_or(input, |(time, _)| time.trim_end());
    if meridiem.is_none() && !raw.contains(':') {
        return None;
    }
    let mut parts = raw.split(':');
    let digits = parts.next()?;
    let mut hour = pair(digits)?;
    if let Some((_, offset)) = meridiem {
        if !(1..=12).contains(&hour) {
            return None;
        }
        hour = hour % 12 + offset;
    } else if dated && digits.len() == 1 && hour < 6 {
        // JChronic's ambiguous hour window starts at 06:00. A leading
        // zero explicitly selects the 24-hour clock.
        hour += 12;
    }
    // Only calendar queries accept lenient two-digit rollover fields.
    // Even 99:99:99 fits in 362439 seconds. Keep other clocks strict.
    let minute = pair(parts.next().unwrap_or("0"))?;
    let second = pair(parts.next().unwrap_or("0"))?;
    if parts.next().is_some() || (!dated && (hour >= 24 || minute >= 60 || second >= 60)) {
        return None;
    }
    Some((hour * 60 + minute) * 60 + second)
}

fn relative(count: &str, unit: &str, direction: i32) -> Option<String> {
    let amount = integer(count)? * direction;
    let unit = match unit.strip_suffix('s').unwrap_or(unit) {
        "second" => "SECONDS",
        "minute" => "MINUTES",
        "hour" => "HOURS",
        "day" => "DAYS",
        "week" => "WEEKS",
        "month" => "MONTHS",
        "year" => "YEARS",
        _ => return None,
    };
    Some(format!("{unit} {amount}"))
}

pub(super) fn parse(raw: &str) -> Option<String> {
    let lower = raw.trim().to_ascii_lowercase();
    let words = lower.split_ascii_whitespace().collect::<Vec<_>>();
    match words.as_slice() {
        ["now"] => return Some("SECONDS 0".into()),
        ["today"] => return Some("today".into()),
        ["midnight"] => return Some("midnight".into()),
        ["noon"] => return Some("day 0 43200".into()),
        ["last", "night"] => return Some("day -1 79200".into()),
        ["last", "week"] => return Some("lastWeek".into()),
        ["last", "month"] => return Some("lastMonth".into()),
        [count, unit, "ago"] => return relative(count, unit, -1),
        [count, unit, "from", "now"] => return relative(count, unit, 1),
        [direction @ ("next" | "last"), weekday] => {
            let n = [
                "monday",
                "tuesday",
                "wednesday",
                "thursday",
                "friday",
                "saturday",
                "sunday",
            ]
            .iter()
            .position(|w| w == weekday)?
                + 1;
            return Some(format!("{direction} {n}"));
        }
        [month, date] | [month, date, _]
            if month
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphabetic)
                && !matches!(*month, "yesterday" | "tomorrow" | "today") =>
        {
            let n = [
                "january",
                "february",
                "march",
                "april",
                "may",
                "june",
                "july",
                "august",
                "september",
                "october",
                "november",
                "december",
            ]
            .iter()
            .position(|m| m == month || &m[..3] == *month)?
                + 1;
            let year = match words.get(2) {
                Some(value) => integer(value).filter(|year| (1901..=9999).contains(year))?,
                None => 0,
            };
            return Some(format!(
                "civil {year} {n} {}",
                pair(date.trim_end_matches(',')).filter(|day| *day <= 31)?
            ));
        }
        _ => {}
    }
    if let Some(seconds) = clock(&lower, false) {
        return Some(format!("day 0 {seconds}"));
    }
    let first = *words.first()?;
    let explicit = words.len() > 1;
    let offset = match first {
        "yesterday" => -1,
        "tomorrow" => 1,
        "today" => 0,
        _ => {
            let [year, month, date] = day(first)?;
            // A guessed day uses the midpoint of its actual duration, even when
            // midnight-to-midnight is not 24 hours. Noon supplied by the caller
            // is instead a fixed elapsed time from the start of that day.
            if !explicit {
                return Some(format!("civil {year} {month} {date}"));
            }
            let seconds = clock(lower[first.len()..].trim(), true)?;
            return Some(format!("date {year} {month} {date} {seconds}"));
        }
    };
    if !explicit {
        return Some(format!("wholeDay {offset}"));
    }
    let seconds = clock(lower[first.len()..].trim(), false)?;
    Some(format!("day {offset} {seconds}"))
}

// Use the same vocabulary for the plugin API and command conversion.
// No timezone, clock or mutable parser state crosses the JVM boundary.
#[fabric::java_export(class = "dev.rustfabric.worldedit.DateQuery", name = "parse")]
fn calendar_fields(input: String) -> String {
    parse(&input).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn guessed_calendar_days_keep_the_full_span() {
        for raw in ["2026-12-25", "12/25/2026", "2026/12/25", "December 25 2026"] {
            assert_eq!(parse(raw).as_deref(), Some("civil 2026 12 25"));
        }
        for raw in [
            "2026-12-25T10:00:00",
            "bad",
            "1900-12-31",
            "January 1, 0000",
            "1 hoursSS ago",
            "2 secondss from now",
            "2026-12-25 100:00",
            "yesterday 13 pm",
        ] {
            assert_eq!(parse(raw), None);
        }
    }
    #[test]
    fn plugin_queries_preserve_fields_and_distinguish_invalid_dates() {
        for raw in [
            "2026-01-01",
            "03/01/2025 08:15:30",
            "2024-11-03 01:30:00",
            "May 1, 2031",
            "next Friday",
            "2 hours ago",
        ] {
            assert_eq!(calendar_fields(raw.into()), parse(raw).unwrap());
        }
        for raw in ["", "雪", "2025-01-01 25:100", "2147483648 days ago"] {
            assert!(calendar_fields(raw.into()).is_empty());
        }
    }

    #[test]
    fn calendar_rollover_is_bounded_and_does_not_relax_relative_clocks() {
        for (raw, want) in [
            ("2025-02-31", "civil 2025 2 31"),
            ("2025-00-00", "civil 2025 0 0"),
            ("2025-02-01 24:00", "date 2025 2 1 86400"),
            ("2025-02-01 99:99:99", "date 2025 2 1 362439"),
            ("2025-02-01 1:02", "date 2025 2 1 46920"),
            ("2025-02-01 01:02", "date 2025 2 1 3720"),
        ] {
            assert_eq!(parse(raw).as_deref(), Some(want));
        }
        for raw in [
            "2025-13-01",
            "2025-02-32",
            "2025-0000-01",
            "10000-01-01",
            "2025-02-01 12:01:100",
            "2025-02-01 2147483647:59",
            "January 32 2025",
            "2147483647:00",
            "24:00",
            "today 12:60",
        ] {
            assert!(parse(raw).is_none(), "{raw}");
        }
    }

    #[test]
    fn offsets_and_explicit_times_preserve_the_session_clock() {
        for (raw, want) in [
            ("yesterday", "wholeDay -1"),
            ("yesterday 2:30 pm", "day -1 52200"),
            ("today 7pm", "day 0 68400"),
            ("2026-03-08", "civil 2026 3 8"),
            ("2026-03-08 12:00", "date 2026 3 8 43200"),
            ("2026-03-08 02:30:00", "date 2026 3 8 9000"),
            ("3 days ago", "DAYS -3"),
            ("1 month ago", "MONTHS -1"),
            ("2 weeks from now", "WEEKS 2"),
            ("next Friday", "next 5"),
            ("midnight", "midnight"),
        ] {
            assert_eq!(parse(raw).as_deref(), Some(want));
        }
    }
}
