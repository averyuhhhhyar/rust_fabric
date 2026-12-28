// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Convert ranged suggestions to replacements for the last space-delimited
//! word. Prefix matches ignore case, while tabs remain part of the word.
use crate::util::string::byte_index;

#[derive(Debug, Clone, Copy)]
pub struct Suggestion<'a> {
    pub text: &'a str,
    pub start: usize,
    pub end: usize,
}

// Java regionMatches(true) compares simple upper/lower case mappings.
// Full uppercasing can expand one character to many (for example ß → SS).
fn simple_case(c: char) -> char {
    let mut upper = c.to_uppercase();
    let first = upper.next().unwrap_or(c);
    let upper = if upper.next().is_some() { c } else { first };
    // Simple lowercase maps İ directly to i, without its combining dot.
    upper.to_lowercase().next().unwrap_or(upper)
}

/// MultiKeyConverter indexes its ASCII names with String.CASE_INSENSITIVE_ORDER.
/// Fold single characters, preserving the ordinary lowercase input without allocation.
pub(crate) fn literal_key(input: &str) -> std::borrow::Cow<'_, str> {
    if input
        .as_bytes()
        .iter()
        .all(|b| b.is_ascii() && !b.is_ascii_uppercase())
    {
        input.into()
    } else {
        std::borrow::Cow::Owned(input.chars().map(simple_case).collect())
    }
}

fn same_prefix(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b) || a.chars().map(simple_case).eq(b.chars().map(simple_case))
}

/// Piston offers only strictly longer choices. Keep the original spelling
/// for replacement and compare exactly the typed number of UTF-16 units.
pub(crate) fn longer_prefix(input: &str) -> impl Fn(&str) -> bool {
    let units = input.encode_utf16().count();
    move |candidate| {
        let end = if candidate.is_ascii() {
            units
        } else if let Some(end) = byte_index(candidate, units) {
            end
        } else {
            return false;
        };
        end < candidate.len() && same_prefix(&candidate[..end], input)
    }
}

// All boundaries are UTF-16 units. Edits wholly before the final word
// disappear. Overlaps retain an exact prefix length for case comparison.
fn align(word: usize, start: usize, end: usize) -> Option<(usize, usize)> {
    if start >= word {
        Some((start, 0))
    } else if end <= word {
        None
    } else {
        Some((word, word - start))
    }
}

/// One batch per Java list. Slot zero receives the last word offset.
/// Each input row starts with a signed start and end. Compact surviving
/// rows in encounter order as source index, preserved end, tail and cut.
/// Java owns malformed substring exceptions and regionMatches semantics.
#[fabric::java_export(class = "dev.rustfabric.worldedit.SuggestionRanges", abi = "panama")]
fn plan(input: &[u16], records: &mut [i32]) -> i32 {
    let Some((header, rows)) = records.split_first_mut() else {
        return -1;
    };
    let (rows, remainder) = rows.as_chunks_mut::<4>();
    if !remainder.is_empty()
        || i32::try_from(input.len()).is_err()
        || i32::try_from(rows.len()).is_err()
    {
        return -1;
    }
    let Some(space) = input.iter().rposition(|&c| c == u16::from(b' ')) else {
        *header = 0;
        return 0;
    };
    let word = space + 1;
    *header = word as i32;
    let mut used = 0;
    for index in 0..rows.len() {
        let [start, end, _, _] = rows[index];
        let Ok(start) = usize::try_from(start) else {
            // String.regionMatches rejects negative source offsets.
            continue;
        };
        let Some((from, cut)) = align(word, start, end.max(0) as usize) else {
            continue;
        };
        rows[used] = [index as i32, from as i32, end, cut as i32];
        used += 1;
    }
    used as i32
}

pub fn fix_suggestions(arguments: &str, suggestions: &[Suggestion<'_>]) -> Vec<String> {
    let Some(space) = arguments.rfind(' ') else {
        return Vec::new();
    };
    let word = space + 1;
    let units = arguments[..word].encode_utf16().count();
    suggestions
        .iter()
        .filter_map(|s| {
            if s.end < s.start {
                return None;
            }
            let (_, prefix) = align(units, s.start, s.end)?;
            let start = byte_index(arguments, s.start)?;
            let end = byte_index(arguments, s.end)?;
            let mut text = s.text;
            if prefix != 0 {
                let cut = byte_index(text, prefix)?;
                if !same_prefix(&arguments[start..word], &text[..cut]) {
                    return None;
                }
                text = &text[cut..];
            }
            Some(format!(
                "{}{}{}",
                &arguments[word..word.max(start)],
                text,
                &arguments[end..]
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_replacements_use_simple_case_without_expansions() {
        for (original, suggested, accepted) in [
            ("K", "k", true),
            ("İ", "i", true),
            ("ẞ", "ß", true),
            ("ßs", "sß", false),
        ] {
            let input = format!("{original} cu");
            let text = format!("{suggested} cube");
            let found = fix_suggestions(
                &input,
                &[Suggestion {
                    text: &text,
                    start: 0,
                    end: input.encode_utf16().count(),
                }],
            );
            if accepted {
                assert_eq!(found, ["cube"]);
            } else {
                assert!(found.is_empty());
            }
        }
    }

    #[test]
    fn adjust_overlapping_ranges_and_skip_changed_prefixes() {
        let input = "/schem load 'my sc";
        let end = input.encode_utf16().count();
        let replacement = |text| Suggestion {
            text,
            start: 12,
            end,
        };
        assert_eq!(
            fix_suggestions(
                input,
                &[
                    replacement("'MY schem'"),
                    replacement("'bad schem'"),
                    Suggestion {
                        text: "1",
                        start: end,
                        end
                    }
                ]
            ),
            ["schem'", "sc1"]
        );
        assert_eq!(
            fix_suggestions(
                "/a b\tc",
                &[Suggestion {
                    text: "cd",
                    start: 5,
                    end: 6
                }]
            ),
            ["b\tcd"]
        );
        assert_eq!(
            fix_suggestions(
                "/a 𝄞x",
                &[Suggestion {
                    text: "y",
                    start: 5,
                    end: 6
                }]
            ),
            ["𝄞y"]
        );
        assert!(
            fix_suggestions(
                "/a 𝄞x",
                &[Suggestion {
                    text: "y",
                    start: 4,
                    end: 6
                }]
            )
            .is_empty()
        );
    }

    #[test]
    fn bulk_plan_preserves_code_units_duplicates_and_raw_java_ranges() {
        let input: Vec<u16> = "/c 🎶 x".encode_utf16().collect();
        let mut rows = [0; 1 + 4 * 7];
        for (row, (start, end)) in rows[1..].as_chunks_mut::<4>().0.iter_mut().zip([
            (0, 6),
            (1, 7),
            (1, 7),
            (4, 7),
            (-1, 7),
            (7, -1),
            (9, 7),
        ]) {
            row[0] = start;
            row[1] = end;
        }
        assert_eq!(plan(&input, &mut rows), 5);
        assert_eq!(rows[0], 6);
        assert_eq!(
            &rows[1..21],
            &[1, 6, 7, 5, 2, 6, 7, 5, 3, 6, 7, 2, 5, 7, -1, 0, 6, 9, 7, 0]
        );
        assert_eq!(plan(&[9, 0xd800], &mut rows), 0);
        assert_eq!(rows[0], 0);
        assert_eq!(plan(&[], &mut []), -1);
        assert_eq!(plan(&input, &mut [0; 3]), -1);
    }
}
