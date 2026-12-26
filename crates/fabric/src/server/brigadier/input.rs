use std::{borrow::Cow, fmt, ops::Range, str::FromStr};

/// Errors refer to byte offsets in the original UTF-8 argument tail.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ParseError {
    pub at: usize,
    pub kind: ErrorKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum ErrorKind {
    MissingWord,
    TrailingWord,
    Expected(&'static str),
    TrailingEscape,
    Unclosed(char),
    UnexpectedClose(char),
    TooDeep,
    UnknownFlag(char),
    MissingFlagValue(char),
    InvalidOffset,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            ErrorKind::MissingWord => f.write_str("expected an argument")?,
            ErrorKind::TrailingWord => f.write_str("unexpected argument")?,
            ErrorKind::Expected(name) => write!(f, "expected {name}")?,
            ErrorKind::TrailingEscape => f.write_str("expected a character after the escape")?,
            ErrorKind::Unclosed(close) => write!(f, "expected a closing {close}")?,
            ErrorKind::UnexpectedClose(close) => write!(f, "unexpected {close}")?,
            ErrorKind::TooDeep => f.write_str("argument nesting exceeds 64 groups")?,
            ErrorKind::UnknownFlag(flag) => write!(f, "unrecognized flag -{flag}")?,
            ErrorKind::MissingFlagValue(flag) => write!(f, "expected a value after -{flag}")?,
            ErrorKind::InvalidOffset => f.write_str("invalid argument offset")?,
        }
        write!(f, " at byte {}", self.at)
    }
}

impl std::error::Error for ParseError {}

/// A borrowed word, retaining the original quoting, escapes and position.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Token<'a> {
    raw: &'a str,
    start: usize,
    quoted: bool,
    escaped: bool,
}

impl<'a> Token<'a> {
    pub fn raw(self) -> &'a str {
        self.raw
    }

    pub fn span(self) -> Range<usize> {
        self.start..self.start + self.raw.len()
    }

    /// Decode an outer quoted string or escaped delimiters on demand.
    /// Nested strings in block expressions and NBT stay intact.
    pub fn value(self) -> Cow<'a, str> {
        let text = if self.quoted {
            &self.raw[1..self.raw.len() - 1]
        } else {
            self.raw
        };
        if !self.escaped {
            return Cow::Borrowed(text);
        }
        let mut decoded = String::with_capacity(text.len());
        let mut chars = text.chars();
        let outer = self.quoted.then(|| char::from(self.raw.as_bytes()[0]));
        let mut depth = 0;
        let mut quote = None;
        while let Some(ch) = chars.next() {
            if ch == '\\'
                && let Some(next) = chars.next()
            {
                let delimiter = next.is_ascii_whitespace()
                    || next == '\\'
                    || Some(next) == outer
                    || (outer.is_none() && "()[]{}\"'".contains(next));
                if !delimiter || depth != 0 || quote.is_some() {
                    decoded.push('\\');
                }
                decoded.push(next);
                continue;
            }
            // Only a validated, balanced Token reaches this pass. Escaped
            // delimiters were consumed above, so they cannot change depth.
            if outer.is_none() {
                match (quote, ch) {
                    (Some(stop), _) if ch == stop => quote = None,
                    (Some(_), _) => {}
                    (_, '"' | '\'') => quote = Some(ch),
                    (_, '(' | '[' | '{') => depth += 1,
                    (_, ')' | ']' | '}') => depth -= 1,
                    _ => {}
                }
            }
            decoded.push(ch);
        }
        Cow::Owned(decoded)
    }

    /// Parse the decoded word with a Rust scalar or a custom FromStr type.
    pub fn parse<T: FromStr>(self) -> Result<T, ParseError> {
        self.value()
            .parse()
            .map_err(|_| self.expected(std::any::type_name::<T>()))
    }

    pub fn expected(self, name: &'static str) -> ParseError {
        ParseError {
            at: self.start,
            kind: ErrorKind::Expected(name),
        }
    }
}

/// A cheap checkpointable cursor. Reading a word never allocates or rewrites
/// its source. Spaces inside balanced (), [] and {} groups remain in the word.
#[derive(Clone, Copy, Debug)]
pub struct Input<'a> {
    raw: &'a str,
    cursor: usize,
}

impl<'a> Input<'a> {
    pub const fn new(raw: &'a str) -> Self {
        Self { raw, cursor: 0 }
    }

    pub fn raw(&self) -> &'a str {
        self.raw
    }

    pub fn remaining(&self) -> &'a str {
        &self.raw[self.cursor..]
    }

    pub fn offset(&self) -> usize {
        self.cursor
    }

    fn word_start(&self) -> usize {
        self.raw.len() - self.remaining().trim_ascii_start().len()
    }

    pub fn read(&mut self) -> Result<Option<Token<'a>>, ParseError> {
        let start = self.word_start();
        if start == self.raw.len() {
            self.cursor = start;
            return Ok(None);
        }
        let text = &self.raw[start..];
        let mut end = text.len();
        let mut closers = [0; 64];
        let mut depth = 0;
        let mut quote = None;
        let mut outer_end = 0;
        let mut escaped = false;
        let mut scan = text.char_indices();
        while let Some((i, ch)) = scan.next() {
            let error = |kind| ParseError {
                at: start + i,
                kind,
            };
            if ch == '\\' {
                if scan.next().is_none() {
                    return Err(error(ErrorKind::TrailingEscape));
                }
                escaped |= depth == 0;
            } else if let Some((at, stop)) = quote {
                if ch == stop {
                    quote = None;
                    if at == 0 {
                        outer_end = i + 1;
                    }
                }
            } else if ch == '"' || ch == '\'' {
                quote = Some((i, ch));
            } else if let Some(close) = closer(ch) {
                let slot = closers
                    .get_mut(depth)
                    .ok_or_else(|| error(ErrorKind::TooDeep))?;
                *slot = close;
                depth += 1;
            } else if matches!(ch, ')' | ']' | '}') {
                if depth == 0 || char::from(closers[depth - 1]) != ch {
                    return Err(error(ErrorKind::UnexpectedClose(ch)));
                }
                depth -= 1;
            } else if depth == 0 && ch.is_ascii_whitespace() {
                end = i;
                break;
            }
        }
        if let Some(close) = quote
            .map(|(_, ch)| ch)
            .or_else(|| (depth != 0).then(|| char::from(closers[depth - 1])))
        {
            return Err(ParseError {
                at: self.raw.len(),
                kind: ErrorKind::Unclosed(close),
            });
        }
        self.cursor = start + end;
        Ok(Some(Token {
            raw: &text[..end],
            start,
            quoted: outer_end == end,
            escaped,
        }))
    }

    pub fn required(&mut self) -> Result<Token<'a>, ParseError> {
        self.read()?.ok_or(ParseError {
            at: self.raw.len(),
            kind: ErrorKind::MissingWord,
        })
    }

    pub fn parse<T: FromStr>(&mut self) -> Result<T, ParseError> {
        self.required()?.parse()
    }

    /// Consume a scalar only if it matches. Invalid syntax, such as an
    /// unclosed quote, is still an error. The cursor stays put on mismatch.
    pub fn optional<T: FromStr>(&mut self) -> Result<Option<T>, ParseError> {
        let mut trial = *self;
        let Some(word) = trial.read()? else {
            return Ok(None);
        };
        let Ok(value) = word.parse() else {
            return Ok(None);
        };
        *self = trial;
        Ok(Some(value))
    }

    /// Return the start of the word under the cursor, tolerating unfinished
    /// quotes and groups. A trailing space starts a new completion.
    pub fn completion_start(&self) -> usize {
        let mut scan = *self;
        loop {
            let start = scan.word_start();
            match scan.read() {
                Ok(Some(_)) if !scan.remaining().is_empty() => {}
                _ => return start,
            }
        }
    }

    pub fn finish(&self) -> Result<(), ParseError> {
        let at = self.word_start();
        if at == self.raw.len() {
            Ok(())
        } else {
            Err(ParseError {
                at,
                kind: ErrorKind::TrailingWord,
            })
        }
    }
}

fn closer(ch: char) -> Option<u8> {
    match ch {
        '(' => Some(b')'),
        '[' => Some(b']'),
        '{' => Some(b'}'),
        _ => None,
    }
}
