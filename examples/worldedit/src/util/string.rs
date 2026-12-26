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

fn close_byte(input: &str) -> Option<usize> {
    let mut stack = Vec::new();
    let mut quote = None;
    let mut chars = input.char_indices();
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
