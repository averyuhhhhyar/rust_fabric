use super::{ErrorKind, Input, ParseError, Token};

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
        let mut args = Arguments::default();
        let mut positional_only = false;
        while let Some(token) = self.read()? {
            let Some(letters) = token.raw().strip_prefix('-').filter(|_| !positional_only) else {
                args.positionals.push(token);
                continue;
            };
            if letters == "-" {
                positional_only = true;
                continue;
            }
            if letters.is_empty()
                || letters.starts_with('.')
                || letters.as_bytes()[0].is_ascii_digit()
                || (permissive
                    && letters
                        .chars()
                        .any(|c| !switches.contains(c) && !valued.contains(c)))
            {
                args.positionals.push(token);
                continue;
            }
            let mut chars = letters.char_indices().peekable();
            while let Some((offset, name)) = chars.next() {
                let at = token.span().start + 1 + offset;
                let error = |kind| ParseError { at, kind };
                let value = if valued.contains(name) {
                    if chars.peek().is_some() {
                        return Err(error(ErrorKind::MissingFlagValue(name)));
                    }
                    Some(
                        self.read()?
                            .ok_or_else(|| error(ErrorKind::MissingFlagValue(name)))?,
                    )
                } else if switches.contains(name) {
                    None
                } else {
                    return Err(error(ErrorKind::UnknownFlag(name)));
                };
                args.flags.push(Flag { name, at, value });
            }
        }
        Ok(args)
    }
}
