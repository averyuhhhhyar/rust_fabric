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

fn same_prefix(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
        || a.chars()
            .flat_map(char::to_uppercase)
            .eq(b.chars().flat_map(char::to_uppercase))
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
