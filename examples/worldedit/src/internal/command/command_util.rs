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

fn same_prefix(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b) || a.chars().map(simple_case).eq(b.chars().map(simple_case))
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
            let start = byte_index(arguments, s.start)?;
            let end = byte_index(arguments, s.end)?;
            let mut text = s.text;
            if start < word {
                if end <= word {
                    return None;
                }
                let cut = byte_index(text, units - s.start)?;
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
}
