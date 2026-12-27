// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! WorldEdit reads one root and rejects some punctuation Minecraft accepts.
//! Check delimiters and key/value positions here. Minecraft still decodes the
//! values and owns the actual compounds, lists, arrays and numeric types.

mod element;

use crate::util::string::{close_utf16, indexed_utf16};
use element::Kind;
use std::{borrow::Cow, ops::Range};

#[derive(Clone, Copy, PartialEq)]
enum Container {
    Compound,
    List(Option<Kind>),
    Array(Kind),
}

#[derive(Clone, Copy, PartialEq)]
enum Need {
    Key,
    Colon,
    Value,
    Separator,
}

#[derive(Debug)]
pub(super) enum Invalid {
    Syntax {
        position: Option<usize>,
        message: String,
    },
    Character {
        position: usize,
        ch: char,
    },
}

impl Invalid {
    fn locate(tag: &str, position: usize, detail: &str) -> String {
        let index = tag[..position].encode_utf16().count();
        format!("At character index {index}: {detail}")
    }

    pub(super) fn message(self, tag: &str) -> String {
        match self {
            Self::Syntax {
                position: None,
                message,
            } => message,
            Self::Syntax {
                position: Some(offset),
                message,
            } => Self::locate(tag, offset, &message),
            Self::Character { position, ch } => {
                Self::locate(tag, position, &format!("Unexpected character: {ch}"))
            }
        }
    }

    /// The reference reports one Java char. For a supplementary code point
    /// that is the high surrogate alone. Preserve this only at the JVM edge.
    pub(super) fn unpaired_message(&self, tag: &str) -> Option<Vec<u16>> {
        let &Self::Character { position, ch } = self else {
            return None;
        };
        if ch.len_utf16() == 1 {
            return None;
        }
        let detail = Self::locate(tag, position, "Unexpected character: ");
        let first = ch.encode_utf16(&mut [0; 2])[0];
        Some(detail.encode_utf16().chain([first]).collect())
    }
}

fn unexpected(position: usize, ch: char, need: Need, container: Container) -> Invalid {
    let expected = match need {
        Need::Key => ", expected Text",
        Need::Colon => ", expected ':'",
        Need::Value if matches!(container, Container::Array(_)) => ", expected Text",
        _ => "",
    };
    Invalid::Syntax {
        position: Some(position),
        message: format!("Unexpected token: '{ch}'{expected}"),
    }
}

fn push_char(word: &mut String, position: usize, ch: char) -> Result<(), Invalid> {
    if ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.' | '_') {
        word.push(ch);
        Ok(())
    } else {
        Err(Invalid::Character { position, ch })
    }
}

/// The same pass operates on UTF-8 byte offsets for commands and UTF-16
/// indices for the already borrowed block literal. Stop at the first root.
fn end(
    mut chars: impl Iterator<Item = (usize, char)>,
    mut replace: impl FnMut(Range<usize>, &str),
) -> Result<usize, Invalid> {
    let mut stack = vec![Container::Compound];
    let mut need = Need::Key;
    let mut last = 0;
    let mut token = None;
    let mut whitespace = false;
    let mut list_start = None;
    let mut word = String::new();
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
        let frame = stack
            .last_mut()
            .expect("the root returns immediately on close");
        if let Some(start) = token {
            match ch {
                ';' if *frame == Container::List(None) && word.len() == 1 => {
                    *frame = Container::Array(match word.as_str() {
                        "B" => Kind::Byte,
                        "I" => Kind::Int,
                        "L" => Kind::Long,
                        _ => {
                            return Err(Invalid::Syntax {
                                position: Some(position),
                                message: format!("Invalid array type: {word}"),
                            });
                        }
                    });
                    need = Need::Value;
                    token = None;
                    continue;
                }
                ',' | ']' | ':' | ';' | '{' | '[' | '}' => {
                    if (matches!(ch, ',' | ']') || matches!(frame, Container::Array(_)))
                        && let Some(value) = frame.scalar(start, &word, false)?
                    {
                        replace(start..position, &value);
                    }
                }
                _ if whitespace => {
                    return Err(Invalid::Syntax {
                        position: Some(position),
                        message: "Found non-terminator after whitespace".into(),
                    });
                }
                _ => {
                    if *frame != Container::Compound {
                        push_char(&mut word, position, ch)?;
                    }
                    continue;
                }
            }
        }
        let frame = *frame;
        match ch {
            ':' if need == Need::Colon => need = Need::Value,
            ',' if need == Need::Separator => {
                need = if frame == Container::Compound {
                    Need::Key
                } else {
                    Need::Value
                };
            }
            '{' | '[' if need == Need::Value && !matches!(frame, Container::Array(_)) => {
                if stack.len() >= 512 {
                    return Err(Invalid::Syntax {
                        position: Some(position),
                        message: "NBT nesting exceeds 512 levels".into(),
                    });
                }
                if ch == '{' {
                    stack.push(Container::Compound);
                    need = Need::Key;
                } else {
                    stack.push(Container::List(None));
                    list_start = Some(here);
                }
            }
            '}' | ']'
                if need == Need::Separator && (ch == '}') == (frame == Container::Compound) =>
            {
                stack.pop();
                if let Some(parent) = stack.last_mut() {
                    parent.element(position, frame.as_element())?;
                } else {
                    return Ok(position);
                }
            }
            ':' | ',' | ';' | '{' | '[' | '}' | ']' => {
                return Err(unexpected(here, ch, need, frame));
            }
            '"' | '\'' if matches!(need, Need::Key | Need::Value) => {
                word.clear();
                let mut escape = false;
                loop {
                    let Some((i, c)) = chars.next() else {
                        return Err(Invalid::Syntax {
                            position: Some(last),
                            message: "Unexpected end of input in quoted value".into(),
                        });
                    };
                    last = i;
                    if escape {
                        escape = false;
                    } else if c == '\\' {
                        escape = true;
                        continue;
                    } else if c == ch {
                        break;
                    }
                    if matches!(frame, Container::Array(_)) {
                        word.push(c);
                    }
                }
                if let Some(value) = stack.last_mut().unwrap().scalar(position, &word, true)? {
                    // Closing quotes have width one in both input encodings.
                    replace(position..last + 1, &value);
                }
                need = if need == Need::Key {
                    Need::Colon
                } else {
                    Need::Separator
                };
            }
            _ if matches!(need, Need::Key | Need::Value) => {
                need = if need == Need::Key {
                    Need::Colon
                } else {
                    Need::Separator
                };
                word.clear();
                if frame != Container::Compound {
                    push_char(&mut word, position, ch)?;
                }
                token = Some(position);
                whitespace = false;
                continue;
            }
            _ => return Err(unexpected(here, ch, need, frame)),
        }
        token = None;
    }
    Err(Invalid::Syntax {
        position: Some(last),
        message: "Unexpected end of input".into(),
    })
}

pub(crate) fn first_tag(tag: &str) -> Result<Cow<'_, str>, String> {
    parse_tag(tag).map_err(|error| error.message(tag))
}

/// Keep canonical input borrowed. WorldEdit also accepts some forms that
/// Minecraft rejects, e.g. quoted integers in int arrays. Rewrite only those
/// elements, preserving the original offsets until all diagnostics are done.
pub(super) fn parse_tag(tag: &str) -> Result<Cow<'_, str>, Invalid> {
    if tag.is_empty() {
        return Ok(Cow::Borrowed(tag));
    }
    let mut rewritten = String::new();
    let mut copied = 0;
    let last = end(tag.char_indices(), |range, value| {
        rewritten.push_str(&tag[copied..range.start]);
        rewritten.push_str(value);
        copied = range.end;
    })?;
    if copied == 0 {
        return Ok(Cow::Borrowed(&tag[..=last]));
    }
    rewritten.push_str(&tag[copied..=last]);
    Ok(Cow::Owned(rewritten))
}

/// An unbalanced tag makes the whole literal malformed. A bounded tag can
/// defer diagnostics or normalization until after the earlier block, actor
/// and property checks. The boolean says whether Minecraft can read it as-is.
pub(crate) fn bounds(tag: &[u16]) -> Option<(usize, bool)> {
    let mut unchanged = true;
    match end(indexed_utf16(tag), |_, _| unchanged = false) {
        Ok(last) => Some((last, unchanged)),
        Err(_) => close_utf16(tag).map(|last| (last, false)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supplementary_errors_preserve_one_java_unit_at_the_original_offset() {
        for array in ["B", "I", "L"] {
            let input = format!("{{a:[{array};😺]}}");
            let issue = parse_tag(&input).unwrap_err();
            let mut expected: Vec<_> = "At character index 6: Unexpected character: "
                .encode_utf16()
                .collect();
            expected.push(0xd83d);
            assert_eq!(issue.unpaired_message(&input), Some(expected));
            assert_eq!(
                issue.message(&input),
                "At character index 6: Unexpected character: 😺"
            );
        }
        for input in ["{a:[I;π]}", "{a:}"] {
            assert!(
                parse_tag(input)
                    .unwrap_err()
                    .unpaired_message(input)
                    .is_none()
            );
        }
        assert!(first_tag("{a:'😺'}").is_ok());
    }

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
    fn numeric_arrays_do_not_coerce_wrong_types_or_overflow() {
        for (tag, index, problem) in [
            ("{a:[I;1b,3]}", 6, "Expected Int token, got Byte[value=1]"),
            ("{a:[B;1]}", 6, "Expected Byte token, got Int[value=1]"),
            (
                "{a:[I;128b]}",
                6,
                "Expected Int token, got String[value=128b]",
            ),
            (
                "{a:[B;1e-5]}",
                6,
                "Expected Byte token, got Double[value=1.0E-5]",
            ),
            (
                "{a:[B;0xf.0p2]}",
                6,
                "Expected Byte token, got Double[value=60.0]",
            ),
            ("{a:[L;1L, 2]}", 10, "Expected Long token, got Int[value=2]"),
            (
                "{'😺':[I;false]}",
                9,
                "Expected Int token, got Byte[value=0]",
            ),
            (
                "{a:[I; 2, 'oops']}",
                10,
                "Expected Int token, got String[value=oops]",
            ),
        ] {
            assert_eq!(
                first_tag(tag).unwrap_err(),
                format!("At character index {index}: {problem}")
            );
            let input: Vec<_> = tag.encode_utf16().collect();
            assert_eq!(bounds(&input), Some((input.len() - 1, false)));
        }
    }

    #[test]
    fn only_noncanonical_tokens_need_a_rewrite() {
        let plain = r#"{v:[1,2],b:[B;1b,-5B],i:[I;1,2],l:[L;1L],str:["1","2"]}"#;
        assert!(matches!(first_tag(plain), Ok(Cow::Borrowed(t)) if t == plain));
        for (raw, canonical) in [
            (
                "{x:[B;true,0b,-128B],y:[I;+1,-2],z:[L;0l,2L]}",
                "{x:[B;1b,0b,-128B],y:[I;+1,-2],z:[L;0l,2L]}",
            ),
            ("{a:[B;true,False,'true']}", "{a:[B;1b,0b,1b]}"),
            (r#"{a:[I;001,+0200,"1",-002]}"#, "{a:[I;1,200,1,-2]}"),
            ("{a:[s,+]}", "{a:[s,'+']}"),
            ("{'😺':[{l:[L;'0123L',-1L]}]}", "{'😺':[{l:[L;123L,-1L]}]}"),
            ("{a:[I; '١','２']}", "{a:[I; 1,2]}"),
        ] {
            let input = format!("{raw} and the next compound");
            assert_eq!(first_tag(&input).unwrap(), canonical);
            assert_eq!(
                bounds(&input.encode_utf16().collect::<Vec<_>>()),
                Some((raw.encode_utf16().count() - 1, false))
            );
            assert_eq!(first_tag(canonical).unwrap(), canonical);
        }
        // A later invalid element is reported against the original text.
        assert_eq!(
            first_tag("{a:[B;false,2]}").unwrap_err(),
            "At character index 12: Expected Byte token, got Int[value=2]"
        );
    }

    #[test]
    fn nested_list_kind_errors_match_the_expected_container() {
        for (raw, expected) in [
            ("{v:[{a:1},2]}", "compound"),
            ("{v:[[1],[I;1]]}", "list"),
            ("{v:[[B;1b],[I;1]]}", "byte array"),
            ("{v:[[I;1],[L;2L]]}", "int array"),
            ("{v:[[L;1L],[B;2b]]}", "long array"),
        ] {
            assert_eq!(
                first_tag(raw).unwrap_err(),
                format!("Expected {expected} start")
            );
        }
    }

    #[test]
    fn lists_are_homogeneous_per_nesting_level() {
        for tag in [
            r#"{x:[1,"x"]}"#,
            "{x:[a,2]}",
            "{x:[1,2b]}",
            "{x:[{a:1},2]}",
            "{x:[[1],[L;2L]]}",
            "{x:[[I;1],[B;1b]]}",
            "{x:[1,B;1b]}",
            "{x:[1,1.0]}",
            "{x:[s,0xf.0p2]}",
        ] {
            assert!(first_tag(tag).is_err(), "{tag}");
        }
        for tag in [
            "{x:[B;1b,0b,-128B],y:[I;+1,-2],z:[L;0l,2L]}",
            "{x:[true,0b]}",
            "{x:[a,'2']}",
            "{x:[{a:2},{b:1L}]}",
            "{x:[[1],[2L]]}",
            "{x:[[I;1],[I;2]]}",
        ] {
            assert_eq!(first_tag(tag).unwrap(), tag);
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
