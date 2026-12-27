// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Translation of CommandArgParser. Escapes are special only at the start
//! of a token or inside a quoted argument. Ordinary tokens borrow the input.
use std::borrow::Cow;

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

fn quoted(input: &str, delimiter: char) -> String {
    let mut output = String::with_capacity(input.len() + 2);
    output.push(delimiter);
    for c in input.chars() {
        if c == delimiter || c == '\\' {
            output.push('\\');
        }
        output.push(c);
    }
    output.push(delimiter);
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
    if input.is_empty() || input.starts_with(['\'', '"', '\\']) || input.chars().any(whitespace) {
        Cow::Owned(quoted(input, '"'))
    } else {
        Cow::Borrowed(input)
    }
}

fn read_quoted(
    input: &str,
    quote: char,
    completions: bool,
) -> Result<(Cow<'_, str>, usize, bool), ParseError> {
    let mut chars = input.char_indices().skip(1);
    let mut start = 1;
    let mut escaped = None::<String>;
    while let Some((at, c)) = chars.next() {
        if c == quote {
            let end = at + 1;
            if input[end..]
                .chars()
                .next()
                .is_some_and(|next| !whitespace(next))
            {
                return Err(ParseError::new(
                    "worldedit.command.parse-error.expected-whitespace-after-quote",
                ));
            }
            let text = finish(escaped, &input[start..at]);
            return Ok((text, end, false));
        }
        if c == '\\' {
            let output = escaped.get_or_insert_with(String::new);
            output.push_str(&input[start..at]);
            let Some((offset, next)) = chars.next() else {
                start = input.len();
                break;
            };
            if next != quote && next != '\\' {
                return Err(ParseError::invalid_escape(next));
            }
            output.push(next);
            start = offset + 1;
        }
    }
    if !completions {
        return Err(ParseError::new(
            "worldedit.command.parse-error.unterminated-quote",
        ));
    }
    Ok((finish(escaped, &input[start..]), input.len(), true))
}

fn finish(escaped: Option<String>, tail: &str) -> Cow<'_, str> {
    if let Some(mut text) = escaped {
        text.push_str(tail);
        Cow::Owned(text)
    } else {
        Cow::Borrowed(tail)
    }
}

fn read_unquoted(
    input: &str,
    completions: bool,
) -> Result<(Cow<'_, str>, usize, bool), ParseError> {
    let start = if let Some(rest) = input.strip_prefix('\\') {
        match rest.chars().next() {
            Some('\'' | '"') => 1,
            Some(c) => return Err(ParseError::invalid_escape(c)),
            None if completions => 1,
            None => {
                return Err(ParseError::new(
                    "worldedit.command.parse-error.invalid-escape-at-end",
                ));
            }
        }
    } else {
        0
    };
    let end = input.find(whitespace).unwrap_or(input.len());
    Ok((Cow::Borrowed(&input[start..end]), end, false))
}

/// Parse all arguments. Retain empty arguments between successive separators
/// and at the end so completions can replace the exact original range.
pub fn parse(mut input: &str, completions: bool) -> Result<Vec<ExtractedArg<'_>>, ParseError> {
    let mut args = Vec::new();
    let mut start = 0;
    loop {
        let (text, bytes, unclosed_quote) = match input.chars().next() {
            Some(delimiter @ ('"' | '\'')) => read_quoted(input, delimiter, completions)?,
            _ => read_unquoted(input, completions)?,
        };
        let end = start + input[..bytes].encode_utf16().count();
        args.push(ExtractedArg {
            text,
            start,
            end,
            unclosed_quote,
        });
        let rest = &input[bytes..];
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
