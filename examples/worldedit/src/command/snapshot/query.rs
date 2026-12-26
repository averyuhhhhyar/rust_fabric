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

fn day(input: &str) -> Option<[i32; 3]> {
    let mut parts = input.split(['-', '/']);
    let first = parts.next()?;
    let middle = integer(parts.next()?)?;
    let last = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    if first.len() == 4 {
        Some([integer(first)?, middle, integer(last)?])
    } else if last.len() == 4 {
        Some([integer(last)?, integer(first)?, middle])
    } else {
        None
    }
}

fn clock(input: &str) -> Option<i32> {
    let meridiem = input
        .strip_suffix("pm")
        .map(|s| (s, 12))
        .or_else(|| input.strip_suffix("am").map(|s| (s, 0)));
    let raw = meridiem.map_or(input, |(time, _)| time.trim_end());
    if meridiem.is_none() && !raw.contains(':') {
        return None;
    }
    let mut parts = raw.split(':');
    let mut hour = integer(parts.next()?)?;
    if let Some((_, offset)) = meridiem {
        if !(1..=12).contains(&hour) {
            return None;
        }
        hour = hour % 12 + offset;
    }
    let minute = integer(parts.next().unwrap_or("0"))?;
    let second = integer(parts.next().unwrap_or("0"))?;
    if parts.next().is_some() || hour >= 24 || minute >= 60 || second >= 60 {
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
            let year = integer(words.get(2).copied().unwrap_or("0"))?;
            return Some(format!(
                "date {year} {n} {} 43200",
                integer(date.trim_end_matches(','))?
            ));
        }
        _ => {}
    }
    if let Some(seconds) = clock(&lower) {
        return Some(format!("day 0 {seconds}"));
    }
    let first = *words.first()?;
    let seconds = if words.len() == 1 {
        43200
    } else {
        clock(lower[first.len()..].trim())?
    };
    let offset = match first {
        "yesterday" => -1,
        "tomorrow" => 1,
        "today" => 0,
        _ => {
            let [year, month, date] = day(first)?;
            return Some(format!("date {year} {month} {date} {seconds}"));
        }
    };
    if words.len() == 1 {
        return Some(format!("wholeDay {offset}"));
    }
    Some(format!("day {offset} {seconds}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn guessed_calendar_days_are_centered_at_noon() {
        for raw in ["2026-12-25", "12/25/2026", "2026/12/25", "December 25 2026"] {
            assert_eq!(parse(raw).as_deref(), Some("date 2026 12 25 43200"));
        }
        for raw in [
            "2026-12-25T10:00:00",
            "bad",
            "1 hoursSS ago",
            "2 secondss from now",
            "2026-12-25 24:00",
            "yesterday 13 pm",
        ] {
            assert_eq!(parse(raw), None);
        }
    }
    #[test]
    fn offsets_and_explicit_times_preserve_the_session_clock() {
        for (raw, want) in [
            ("yesterday", "wholeDay -1"),
            ("yesterday 2:30 pm", "day -1 52200"),
            ("today 7pm", "day 0 68400"),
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
