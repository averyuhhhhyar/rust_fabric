// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! WorldEdit reads one root and rejects some punctuation Minecraft accepts.
//! Check delimiters and key/value positions here. Minecraft still decodes the
//! values and owns the actual compounds, lists, arrays and numeric types.

use crate::util::string::{close_utf16, indexed_utf16};

#[derive(Clone, Copy, PartialEq)]
enum Container {
    Compound,
    List,
    Array,
}

#[derive(Clone, Copy, PartialEq)]
enum Need {
    Key,
    Colon,
    Value,
    Separator,
}

struct Invalid {
    position: usize,
    message: String,
}

fn unexpected(position: usize, ch: char, need: Need, container: Container) -> Invalid {
    let expected = match need {
        Need::Key => ", expected Text",
        Need::Colon => ", expected ':'",
        Need::Value if container == Container::Array => ", expected Text",
        _ => "",
    };
    Invalid {
        position,
        message: format!("Unexpected token: '{ch}'{expected}"),
    }
}

/// The same pass operates on UTF-8 byte offsets for commands and UTF-16
/// indices for the already borrowed block literal. Stop at the first root.
fn end(mut chars: impl Iterator<Item = (usize, char)>) -> Result<usize, Invalid> {
    let mut stack = vec![Container::Compound];
    let mut need = Need::Key;
    let mut last = 0;
    let mut token = None;
    let mut whitespace = false;
    let mut list_start = None;
    let mut single = false;
    if let Some((position, ch)) = chars.find(|(_, c)| !c.is_whitespace()) {
        if ch != '{' {
            return Err(unexpected(position, ch, Need::Value, Container::Compound));
        }
        last = position;
    }
    while let Some((position, ch)) = chars.next() {
        if ch.is_whitespace() {
            whitespace = token.is_some();
            continue;
        }
        // The reference peeks at the first element to distinguish a list from
        // a typed array. A missing first element points back to the opener.
        let here = list_start.take().unwrap_or(position);
        last = position;
        let frame = *stack.last().expect("the root returns immediately on close");
        match ch {
            ':' if need == Need::Colon => need = Need::Value,
            ',' if need == Need::Separator => {
                need = if frame == Container::Compound {
                    Need::Key
                } else {
                    Need::Value
                };
            }
            ';' if frame == Container::List
                && single
                && let Some(kind) = token =>
            {
                if !matches!(kind, 'B' | 'I' | 'L') {
                    return Err(Invalid {
                        position,
                        message: format!("Invalid array type: {kind}"),
                    });
                }
                *stack.last_mut().unwrap() = Container::Array;
                need = Need::Value;
            }
            '{' | '[' if need == Need::Value && frame != Container::Array => {
                if stack.len() >= 512 {
                    return Err(Invalid {
                        position,
                        message: "NBT nesting exceeds 512 levels".into(),
                    });
                }
                if ch == '{' {
                    stack.push(Container::Compound);
                    need = Need::Key;
                } else {
                    stack.push(Container::List);
                    list_start = Some(here);
                }
            }
            '}' | ']'
                if need == Need::Separator && (ch == '}') == (frame == Container::Compound) =>
            {
                stack.pop();
                if stack.is_empty() {
                    return Ok(position);
                }
            }
            ':' | ',' | ';' | '{' | '[' | '}' | ']' => {
                return Err(unexpected(here, ch, need, frame));
            }
            '"' | '\'' if matches!(need, Need::Key | Need::Value) => {
                let mut escape = false;
                loop {
                    let Some((i, c)) = chars.next() else {
                        return Err(Invalid {
                            position: last,
                            message: "Unexpected end of input in quoted value".into(),
                        });
                    };
                    last = i;
                    if escape {
                        escape = false;
                    } else if c == '\\' {
                        escape = true;
                    } else if c == ch {
                        break;
                    }
                }
                need = if need == Need::Key {
                    Need::Colon
                } else {
                    Need::Separator
                };
            }
            _ if token.is_some() => {
                single = false;
                if whitespace {
                    return Err(Invalid {
                        position,
                        message: "Found non-terminator after whitespace".into(),
                    });
                }
                continue;
            }
            _ if matches!(need, Need::Key | Need::Value) => {
                need = if need == Need::Key {
                    Need::Colon
                } else {
                    Need::Separator
                };
                single = true;
                token = Some(ch);
                whitespace = false;
                continue;
            }
            _ => return Err(unexpected(here, ch, need, frame)),
        }
        token = None;
    }
    Err(Invalid {
        position: last,
        message: "Unexpected end of input".into(),
    })
}

pub(crate) fn first_tag(tag: &str) -> Result<&str, String> {
    if tag.is_empty() {
        return Ok(tag);
    }
    match end(tag.char_indices()) {
        Ok(last) => Ok(&tag[..=last]),
        Err(Invalid { position, message }) => {
            let index = tag[..position].encode_utf16().count();
            Err(format!("At character index {index}: {message}"))
        }
    }
}

/// On invalid input, preserve the distinction between unbalanced delimiters
/// (a malformed block literal) and a bounded tag whose diagnostic has to wait
/// for earlier block type, actor and property checks.
pub(crate) fn bounds(tag: &[u16]) -> Option<(usize, bool)> {
    match end(indexed_utf16(tag)) {
        Ok(last) => Some((last, true)),
        Err(_) => close_utf16(tag).map(|last| (last, false)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_spans_and_item_errors_agree_on_the_first_bad_token() {
        for (tag, offset, problem) in [
            ("{a:[ ]}", 3, "Unexpected token: ']'"),
            ("{a:[[]]}", 3, "Unexpected token: ']'"),
            ("{a:[,]}", 3, "Unexpected token: ','"),
            ("{a:[Q;4]}", 5, "Invalid array type: Q"),
            ("{}", 1, "Unexpected token: '}', expected Text"),
            ("{invalid}", 8, "Unexpected token: '}', expected ':'"),
            (
                "{id:'minecraft:chest',Items:[]}",
                28,
                "Unexpected token: ']'",
            ),
            ("{'😺':[]}", 6, "Unexpected token: ']'"),
            ("{a:{b}}", 5, "Unexpected token: '}', expected ':'"),
            ("{v:1,w:[x,]}", 10, "Unexpected token: ']'"),
            ("{a:[I;]}", 6, "Unexpected token: ']', expected Text"),
            ("{a:1 b:2}", 5, "Found non-terminator after whitespace"),
        ] {
            assert_eq!(
                first_tag(tag).unwrap_err(),
                format!("At character index {offset}: {problem}")
            );
            let input: Vec<_> = tag.encode_utf16().collect();
            assert_eq!(bounds(&input), Some((input.len() - 1, false)));
        }
    }

    #[test]
    fn quoted_punctuation_and_typed_arrays_retain_the_root_boundary() {
        for tag in [
            "{a:[I;1,2]}",
            r#"{a:"}{",b:[{c:"\\\""}]}"#,
            "{x:[[1]]}",
            "{a: 1, b : 2}",
            "{'😀':['ö', '𐐀']}",
        ] {
            let with_extra = format!("{tag};extra");
            assert_eq!(first_tag(&with_extra).unwrap(), tag);
            let utf16: Vec<_> = with_extra.encode_utf16().collect();
            assert_eq!(bounds(&utf16), Some((tag.encode_utf16().count() - 1, true)));
        }
        assert_eq!(bounds(&[123, 97, 58, 39, 0xd800, 39, 125]), Some((6, true)));
        assert_eq!(bounds(&"{a:[1}".encode_utf16().collect::<Vec<_>>()), None);
        assert!(first_tag(&format!("{{a:{}1{}}}", "[".repeat(512), "]".repeat(512))).is_err());
    }
}
