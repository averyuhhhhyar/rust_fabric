use super::{ErrorKind, Input, ParseError, Token};

/// Whether a short flag is self-contained or consumes the following word.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum FlagKind {
    Switch,
    Value,
}

/// One decoded argument classified without allocating or splitting it again.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum FlagWord<'a> {
    Positional,
    End,
    Group {
        /// Short flags in order, excluding the initial hyphen.
        switches: &'a str,
        /// The final flag when it consumes the next argument.
        option: Option<char>,
    },
}

impl<'a> FlagWord<'a> {
    /// Parse a word from a custom lexer. Return None from classify for an
    /// unknown letter to preserve the entire word as a positional argument.
    /// An option followed by another recognized flag is an error. Offsets
    /// are UTF-8 byte indices within the word, including its initial hyphen.
    /// After End, the caller should treat the remaining words as positional.
    pub fn parse(
        word: &'a str,
        classify: impl Fn(char) -> Option<FlagKind>,
    ) -> Result<Self, ParseError> {
        Self::split(word, classify, true)
    }

    fn split(
        word: &'a str,
        classify: impl Fn(char) -> Option<FlagKind>,
        permissive: bool,
    ) -> Result<Self, ParseError> {
        let Some(letters) = word.strip_prefix('-') else {
            return Ok(Self::Positional);
        };
        if letters == "-" {
            return Ok(Self::End);
        }
        if letters.is_empty() || letters.starts_with('.') || letters.as_bytes()[0].is_ascii_digit()
        {
            return Ok(Self::Positional);
        }
        let mut option = None;
        for (offset, name) in letters.char_indices() {
            let Some(kind) = classify(name) else {
                if permissive {
                    return Ok(Self::Positional);
                }
                return Err(ParseError {
                    at: offset + 1,
                    kind: ErrorKind::UnknownFlag(name),
                });
            };
            if kind == FlagKind::Value && option.is_none() {
                // In permissive mode, an unknown letter farther along can
                // still make the whole group a literal (e.g. a block mask).
                option = Some((offset, name));
                if !permissive {
                    break;
                }
            }
        }
        let Some((offset, name)) = option else {
            return Ok(Self::Group {
                switches: letters,
                option: None,
            });
        };
        if offset + name.len_utf8() != letters.len() {
            return Err(ParseError {
                at: offset + 1,
                kind: ErrorKind::MissingFlagValue(name),
            });
        }
        Ok(Self::Group {
            switches: &letters[..offset],
            option: Some(name),
        })
    }
}

/// The position refers to the individual letter, including in grouped flags.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Flag<'a> {
    pub name: char,
    pub at: usize,
    pub value: Option<Token<'a>>,
}

/// Switches, option values and positional arguments retain their original
/// spans. Repeated flags remain in input order.
#[derive(Debug, Default)]
pub struct Arguments<'a> {
    flags: Vec<Flag<'a>>,
    positionals: Vec<Token<'a>>,
}

impl<'a> Arguments<'a> {
    pub fn flags(&self) -> &[Flag<'a>] {
        &self.flags
    }

    pub fn positionals(&self) -> &[Token<'a>] {
        &self.positionals
    }

    pub fn has(&self, name: char) -> bool {
        self.flags.iter().any(|flag| flag.name == name)
    }

    /// The last occurrence wins for a single-valued option. Iterate `flags()`
    /// to reject duplicates or support repeated options.
    pub fn value(&self, name: char) -> Option<Token<'a>> {
        self.flags
            .iter()
            .rev()
            .find(|flag| flag.name == name)?
            .value
    }
}

impl<'a> Input<'a> {
    /// Parse remaining arguments. `switches` names boolean short flags and
    /// `valued` names options consuming the next word. A valued option must
    /// be the final letter of its group. `--` ends flag processing.
    pub fn flags(&mut self, switches: &str, valued: &str) -> Result<Arguments<'a>, ParseError> {
        self.split_flags(switches, valued, false)
    }

    /// Preserve an entire unrecognized flag group as a positional token,
    /// useful when block patterns can also start with '-'.
    pub fn flags_permissive(
        &mut self,
        switches: &str,
        valued: &str,
    ) -> Result<Arguments<'a>, ParseError> {
        self.split_flags(switches, valued, true)
    }

    fn split_flags(
        &mut self,
        switches: &str,
        valued: &str,
        permissive: bool,
    ) -> Result<Arguments<'a>, ParseError> {
        let classify = |name: char| {
            if valued.contains(name) {
                Some(FlagKind::Value)
            } else if switches.contains(name) {
                Some(FlagKind::Switch)
            } else {
                None
            }
        };
        let mut args = Arguments::default();
        let mut positional_only = false;
        while let Some(token) = self.read()? {
            if positional_only {
                args.positionals.push(token);
                continue;
            }
            let start = token.span().start;
            let word =
                FlagWord::split(token.raw(), classify, permissive).map_err(|error| ParseError {
                    at: start + error.at,
                    ..error
                })?;
            match word {
                FlagWord::Positional => args.positionals.push(token),
                FlagWord::End => positional_only = true,
                FlagWord::Group { switches, option } => {
                    args.flags
                        .extend(switches.char_indices().map(|(offset, name)| Flag {
                            name,
                            at: start + 1 + offset,
                            value: None,
                        }));
                    if let Some(name) = option {
                        let at = start + 1 + switches.len();
                        let value = self.read()?.ok_or(ParseError {
                            at,
                            kind: ErrorKind::MissingFlagValue(name),
                        })?;
                        args.flags.push(Flag {
                            name,
                            at,
                            value: Some(value),
                        });
                    }
                }
            }
        }
        Ok(args)
    }
}
