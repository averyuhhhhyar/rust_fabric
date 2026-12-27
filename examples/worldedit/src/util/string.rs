// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Matching brackets in WorldEdit masks and block-state patterns.
//! Public indices are UTF-16 offsets to match Java command suggestions.

pub(crate) fn byte_index(input: &str, offset: usize) -> Option<usize> {
    if offset > input.len() {
        return None;
    }
    let mut units = 0;
    for (i, ch) in input.char_indices() {
        if units == offset {
            return Some(i);
        }
        units += ch.len_utf16();
        if units > offset {
            return None;
        }
    }
    (units == offset).then_some(input.len())
}

fn match_close(mut chars: impl Iterator<Item = (usize, char)>) -> Option<usize> {
    let mut stack = Vec::new();
    let mut quote = None;
    while let Some((index, c)) = chars.next() {
        if let Some(delimiter) = quote {
            if c == '\\' {
                chars.next();
            } else if c == delimiter {
                quote = None;
            }
        } else {
            match c {
                '\'' | '"' => quote = Some(c),
                '{' => stack.push('}'),
                '[' => stack.push(']'),
                '}' | ']' => {
                    if stack.pop() != Some(c) {
                        return None;
                    }
                    if stack.is_empty() {
                        return Some(index);
                    }
                }
                _ => {}
            }
        }
    }
    None
}

fn close_byte(input: &str) -> Option<usize> {
    match_close(input.char_indices())
}

/// Java strings may contain unpaired surrogates. They are never brackets,
/// escapes or quote delimiters, but still contribute one unit to an offset.
pub(crate) fn indexed_utf16(input: &[u16]) -> impl Iterator<Item = (usize, char)> {
    input.iter().copied().enumerate().map(|(offset, unit)| {
        (
            offset,
            char::from_u32(u32::from(unit)).unwrap_or(char::REPLACEMENT_CHARACTER),
        )
    })
}

pub(crate) fn close_utf16(input: &[u16]) -> Option<usize> {
    match_close(indexed_utf16(input))
}

pub fn find_matching_close_bracket(input: &str, open: usize) -> Option<usize> {
    let tail = &input[byte_index(input, open)?..];
    let end = close_byte(tail)?;
    Some(open + tail[..end].encode_utf16().count())
}

/// Retain an unmatched construct as part of the final segment. This lets
/// a completion parser operate on a partially typed property or NBT value.
pub fn split_outside_brackets(input: &str, delimiter: impl Fn(char) -> bool) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut skip_until = 0;
    for (index, c) in input.char_indices() {
        if index < skip_until {
            continue;
        }
        if matches!(c, '{' | '[') {
            let Some(end) = close_byte(&input[index..]) else {
                break;
            };
            skip_until = index + end + 1;
        } else if delimiter(c) {
            parts.push(&input[start..index]);
            start = index + c.len_utf8();
        }
    }
    parts.push(&input[start..]);
    parts
}

/// WorldEdit distances count UTF-16 units, matching Java String indexing.
pub fn levenshtein_distance(left: &str, right: &str) -> usize {
    distance_utf16(
        &left.encode_utf16().collect::<Vec<_>>(),
        &right.encode_utf16().collect::<Vec<_>>(),
    )
}

fn trim_common<'a>(left: &'a [u16], right: &'a [u16]) -> (&'a [u16], &'a [u16]) {
    let start = left.iter().zip(right).take_while(|(a, b)| a == b).count();
    let (left, right) = (&left[start..], &right[start..]);
    let end = left
        .iter()
        .rev()
        .zip(right.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    (&left[..left.len() - end], &right[..right.len() - end])
}

pub(crate) fn distance_utf16(left: &[u16], right: &[u16]) -> usize {
    let (left, right) = trim_common(left, right);
    let (short, long) = if left.len() <= right.len() {
        (left, right)
    } else {
        (right, left)
    };
    if short.is_empty() {
        return long.len();
    }
    let mut cost: Vec<usize> = (0..=short.len()).collect();
    for (row, c) in long.iter().enumerate() {
        let mut diagonal = row;
        cost[0] = row + 1;
        for (i, other) in short.iter().enumerate() {
            let replace = diagonal + usize::from(c != other);
            diagonal = cost[i + 1];
            cost[i + 1] = replace.min(1 + cost[i].min(diagonal));
        }
    }
    cost[short.len()]
}

/// Exact matches take precedence. WorldEdit fuzzy lookup then accepts the first
/// key beginning with the same UTF-16 unit at an edit distance of one.
pub fn fuzzy_match(name: &str, key: &str) -> bool {
    near_units(name.encode_utf16(), key.encode_utf16())
}

pub(crate) fn near_utf16(name: &[u16], key: &[u16]) -> bool {
    name.len().abs_diff(key.len()) <= 1 && near_units(name.iter().copied(), key.iter().copied())
}

fn near_units(
    mut left: impl Iterator<Item = u16> + Clone,
    mut right: impl Iterator<Item = u16> + Clone,
) -> bool {
    if left.next() != right.next() {
        return false;
    }
    loop {
        let (a, b) = (left.next(), right.next());
        if a.is_none() && b.is_none() {
            return true;
        }
        if a != b {
            // Try a substitution, deletion or insertion at the first difference.
            return left.clone().eq(right.clone())
                || a.into_iter().chain(left.clone()).eq(right.clone())
                || b.into_iter().chain(right).eq(left);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bracket_scanner_understands_nested_values_and_escaped_quotes() {
        let value = r#"𝄞[{x:'a\'}b',y:"]"}]z"#;
        assert_eq!(
            find_matching_close_bracket(value, 2),
            Some(value.encode_utf16().count() - 2)
        );
        assert_eq!(find_matching_close_bracket(value, 1), None);
        for unbalanced in ["", "}", "[}", "{['}']]", "['x]", "[{]}", "[]"] {
            let expected = (unbalanced == "[]").then_some(1);
            assert_eq!(find_matching_close_bracket(unbalanced, 0), expected);
        }
    }

    #[test]
    fn splitting_preserves_empty_slots_and_an_unfinished_tail() {
        assert_eq!(
            split_outside_brackets("a,,b[x,y]{t:'a,b'},c[z,", |c| c == ','),
            ["a", "", "b[x,y]{t:'a,b'}", "c[z,"]
        );
        assert_eq!(
            split_outside_brackets("α🔥β🔥", |c| c == '🔥'),
            ["α", "β", ""]
        );
    }
}

#[cfg(test)]
mod distance_tests {
    use super::*;

    #[test]
    fn distance_counts_java_code_units() {
        assert_eq!(levenshtein_distance("axe", "axes"), 1);
        assert_eq!(levenshtein_distance("stone", "stove"), 1);
        assert_eq!(levenshtein_distance("kitten", "sitting"), 3);
        assert_eq!(levenshtein_distance("🪓", ""), 2);
        assert_eq!(levenshtein_distance("🪓", "🪔"), 1);
        assert_eq!(distance_utf16(&[0xd800, 1], &[0xdfff, 1]), 1);
        assert!(fuzzy_match("stone", "stones"));
        assert!(!fuzzy_match("stone", "stnoe"));
        assert!(!fuzzy_match("stone", "atone"));
    }

    #[test]
    fn fuzzy_path_agrees_with_edit_distance() {
        let mut strings = vec![Vec::new()];
        for _ in 0..4 {
            strings = strings
                .into_iter()
                .flat_map(|s| {
                    let a = [&s[..], &[97]].concat();
                    let b = [&s[..], &[98]].concat();
                    [s, a, b]
                })
                .collect();
        }
        strings.sort_unstable();
        strings.dedup();
        for left in &strings {
            for right in &strings {
                let expected = left.first() == right.first() && distance_utf16(left, right) <= 1;
                assert_eq!(near_utf16(left, right), expected, "{left:?} {right:?}");
            }
        }
    }
}
