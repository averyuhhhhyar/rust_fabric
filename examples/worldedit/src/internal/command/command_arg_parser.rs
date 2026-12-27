// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Translation of CommandArgParser. Escapes are special only at the start
//! of a token or inside a quoted argument. Ordinary tokens borrow the input.
use std::borrow::Cow;
mod jvm;
pub(crate) use jvm::activate;

#[derive(Debug, PartialEq, Eq)]
pub struct ExtractedArg<'a> {
    pub text: Cow<'a, str>,
    /// Original half-open range including any opening and closing quotes.
    pub start: usize,
    pub end: usize,
    /// True only for unfinished quotes during completion.
    pub unclosed_quote: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ParseError {
    pub translation_key: &'static str,
    pub args: Vec<String>,
}

const INVALID_ESCAPE: &str = "worldedit.command.parse-error.invalid-escaped-character";
const INVALID_ESCAPE_LABEL: &str = "Invalid escaped character: ";

impl ParseError {
    fn new(translation_key: &'static str) -> Self {
        Self {
            translation_key,
            args: Vec::new(),
        }
    }

    /// Java reports a single char after the backslash. A supplementary
    /// character therefore ends the diagnostic with an unpaired high surrogate.
    pub(crate) fn surrogate_message(&self, prefix: &str) -> Option<Vec<u16>> {
        if self.translation_key != INVALID_ESCAPE {
            return None;
        }
        let unit = self.args.first()?.encode_utf16().next()?;
        if !matches!(unit, 0xd800..=0xdbff) {
            return None;
        }
        Some(
            prefix
                .encode_utf16()
                .chain(INVALID_ESCAPE_LABEL.encode_utf16())
                .chain([unit])
                .collect(),
        )
    }

    fn invalid_escape(c: char) -> Self {
        Self {
            translation_key: INVALID_ESCAPE,
            args: vec![c.to_string()],
        }
    }
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.translation_key {
            "worldedit.command.parse-error.invalid-escape-at-end" => {
                f.write_str("Invalid escape at end of input")
            }
            "worldedit.command.parse-error.expected-whitespace-after-quote" => {
                f.write_str("Expected whitespace after quote")
            }
            "worldedit.command.parse-error.unterminated-quote" => f.write_str("Unterminated quote"),
            INVALID_ESCAPE => write!(
                f,
                "{INVALID_ESCAPE_LABEL}{}",
                self.args.first().map_or("", String::as_str)
            ),
            _ => f.write_str(self.translation_key),
        }
    }
}

impl std::error::Error for ParseError {}

// Character.isWhitespace additionally recognizes the ISO separators and
// excludes no-break spaces and NEXT LINE from the Unicode White_Space set.
fn whitespace(c: char) -> bool {
    match c {
        '\u{1c}'..='\u{1f}' => true,
        '\u{85}' | '\u{a0}' | '\u{2007}' | '\u{202f}' => false,
        _ => c.is_whitespace(),
    }
}

fn needs_quotes(mut chars: impl Iterator<Item = char>) -> bool {
    match chars.next() {
        None | Some('"' | '\'' | '\\') => true,
        Some(first) => whitespace(first) || chars.any(whitespace),
    }
}

fn write_quoted<T: Copy + Eq>(
    input: impl Iterator<Item = T>,
    delimiter: T,
    slash: T,
    mut push: impl FnMut(T),
) {
    push(delimiter);
    for c in input {
        if c == delimiter || c == slash {
            push(slash);
        }
        push(c);
    }
    push(delimiter);
}

fn quoted(input: &str, delimiter: char) -> String {
    let mut output = String::with_capacity(input.len() + 2);
    write_quoted(input.chars(), delimiter, '\\', |c| output.push(c));
    output
}

pub fn quote(input: &str, delimiter: char) -> Result<String, ParseError> {
    if !matches!(delimiter, '\'' | '"') {
        return Err(ParseError {
            translation_key: "Not a quote character",
            args: vec![delimiter.to_string()],
        });
    }
    Ok(quoted(input, delimiter))
}

pub fn escape(input: &str) -> Cow<'_, str> {
    if needs_quotes(input.chars()) {
        Cow::Owned(quoted(input, '"'))
    } else {
        Cow::Borrowed(input)
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Failure {
    TrailingEscape,
    InvalidEscape(usize),
    Unterminated,
    MissingSpace,
}

impl Failure {
    fn error(self, input: &str) -> ParseError {
        match self {
            Self::TrailingEscape => {
                ParseError::new("worldedit.command.parse-error.invalid-escape-at-end")
            }
            Self::InvalidEscape(at) => {
                // The scanner records the offset returned by char_indices.
                ParseError::invalid_escape(input[at..].chars().next().expect("offending character"))
            }
            Self::Unterminated => {
                ParseError::new("worldedit.command.parse-error.unterminated-quote")
            }
            Self::MissingSpace => {
                ParseError::new("worldedit.command.parse-error.expected-whitespace-after-quote")
            }
        }
    }
}

struct Token {
    // Delimiters are part of the original range, but not the text range.
    text: std::ops::Range<usize>,
    end: usize,
    unclosed: bool,
    escapes: bool,
}

// Offsets are in the original representation. Only ASCII delimiters and
// escapes advance an offset explicitly. All other boundaries come from input.
fn scan(
    mut chars: impl Iterator<Item = (usize, char)>,
    len: usize,
    completions: bool,
) -> Result<Token, Failure> {
    let start = match chars.next() {
        Some((_, delimiter @ ('\'' | '"'))) => {
            let mut escapes = false;
            while let Some((at, c)) = chars.next() {
                if c == delimiter {
                    if chars.next().is_some_and(|(_, next)| !whitespace(next)) {
                        return Err(Failure::MissingSpace);
                    }
                    return Ok(Token {
                        text: 1..at,
                        end: at + 1,
                        unclosed: false,
                        escapes,
                    });
                }
                if c == '\\' {
                    escapes = true;
                    let Some((offset, next)) = chars.next() else {
                        break;
                    };
                    if next != delimiter && next != '\\' {
                        return Err(Failure::InvalidEscape(offset));
                    }
                }
            }
            if !completions {
                return Err(Failure::Unterminated);
            }
            return Ok(Token {
                text: 1..len,
                end: len,
                unclosed: true,
                escapes,
            });
        }
        Some((_, '\\')) => match chars.next() {
            Some((_, '\'' | '"')) => 1,
            Some((offset, _)) => return Err(Failure::InvalidEscape(offset)),
            None if completions => 1,
            None => return Err(Failure::TrailingEscape),
        },
        Some((_, c)) if whitespace(c) => {
            return Ok(Token {
                text: 0..0,
                end: 0,
                unclosed: false,
                escapes: false,
            });
        }
        _ => 0,
    };
    let end = chars
        .find_map(|(at, c)| whitespace(c).then_some(at))
        .unwrap_or(len);
    Ok(Token {
        text: start..end,
        end,
        unclosed: false,
        escapes: false,
    })
}

// Escapes have already been validated. For an unfinished quoted completion,
// a terminal unmatched backslash contributes to the span but not its text.
fn keep_literal<T: Copy + Eq>(slash: T) -> impl FnMut(T) -> bool {
    let mut escaped = false;
    move |unit| {
        escaped = !escaped && unit == slash;
        !escaped
    }
}

/// Parse all arguments. Retain empty arguments between successive separators
/// and at the end so completions can replace the exact original range.
pub fn parse(mut input: &str, completions: bool) -> Result<Vec<ExtractedArg<'_>>, ParseError> {
    let mut args = Vec::new();
    let mut start = 0;
    loop {
        let token =
            scan(input.char_indices(), input.len(), completions).map_err(|e| e.error(input))?;
        let content = &input[token.text];
        let text = if token.escapes {
            let mut keep = keep_literal('\\');
            Cow::Owned(content.chars().filter(|&c| keep(c)).collect())
        } else {
            Cow::Borrowed(content)
        };
        let end = start + input[..token.end].encode_utf16().count();
        args.push(ExtractedArg {
            text,
            start,
            end,
            unclosed_quote: token.unclosed,
        });
        let rest = &input[token.end..];
        let Some(separator) = rest.chars().next() else {
            return Ok(args);
        };
        debug_assert!(whitespace(separator));
        start = end + separator.len_utf16();
        input = &rest[separator.len_utf8()..];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_group_separators_do_not_fold_into_the_child() {
        for completion in [false, true] {
            let parsed = parse("/schem  load   'my world' ", completion).unwrap();
            let parts: Vec<_> = parsed.iter().map(|arg| arg.text.as_ref()).collect();
            assert_eq!(parts, ["/schem", "", "load", "", "", "my world", ""]);
        }
    }

    #[test]
    fn ranges_preserve_empty_arguments_and_java_whitespace() {
        let tokens = parse(" \u{1d}𝄞\u{a0}x ", false).unwrap();
        let actual: Vec<_> = tokens
            .iter()
            .map(|t| (t.text.as_ref(), t.start, t.end))
            .collect();
        assert_eq!(
            actual,
            [("", 0, 0), ("", 1, 1), ("𝄞\u{a0}x", 2, 6), ("", 7, 7)]
        );
        assert!(matches!(tokens[2].text, Cow::Borrowed(_)));
    }

    #[test]
    fn escaped_arguments_round_trip_as_one_token() {
        for item in [
            "",
            "a",
            "\\",
            "a b",
            "'a b'",
            "\"x\\",
            "麺",
            "🪓\n🪓",
            "a\\z",
            "🪓\"foo",
        ] {
            for encoded in [
                escape(item).into_owned(),
                quote(item, '\'').unwrap(),
                quote(item, '"').unwrap(),
            ] {
                let args = parse(&encoded, false).unwrap();
                assert_eq!(args.len(), 1);
                assert_eq!(args[0].text, item);
                assert_eq!(args[0].end, encoded.encode_utf16().count());
                assert!(!args[0].unclosed_quote);
            }
        }
        assert!(quote("x", '/').is_err());
    }

    #[test]
    fn only_supplementary_invalid_escapes_need_a_java_code_unit_reply() {
        let prefix: Vec<_> = "⚠ Invalid escaped character: ".encode_utf16().collect();
        for (input, high) in [
            ("\\\u{10000}", 0xd800),
            ("'a\\😀'", 0xd83d),
            ("\"\\\u{10ffff}\"", 0xdbff),
        ] {
            for completion in [false, true] {
                let error = parse(input, completion).unwrap_err();
                let units = error.surrogate_message("⚠ ").unwrap();
                assert_eq!(units.split_last(), Some((&high, prefix.as_slice())));
            }
        }
        for input in ["\\a", "'\\α'", "'\\", "'a'x"] {
            let error = parse(input, false).unwrap_err();
            assert!(error.surrogate_message("⚠ ").is_none());
        }
    }

    #[test]
    fn parse_errors_distinguish_incomplete_and_invalid_escapes() {
        for (input, key) in [
            ("\\", "invalid-escape-at-end"),
            ("'a\\", "unterminated-quote"),
            ("'a'x", "expected-whitespace-after-quote"),
            ("\\a", "invalid-escaped-character"),
            ("'a\\\"'", "invalid-escaped-character"),
        ] {
            let err = parse(input, false).unwrap_err();
            assert!(err.translation_key.ends_with(key));
        }
        assert!(parse("'\\x", true).is_err());
        let args = parse("a '🪓\\", true).unwrap();
        assert!(args[1].unclosed_quote);
        assert_eq!(
            (args[1].text.as_ref(), args[1].start, args[1].end),
            ("🪓", 2, 6)
        );
        assert_eq!(parse("\\", true).unwrap()[0].end, 1);
    }
}
