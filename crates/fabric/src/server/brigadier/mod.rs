//! Parsers for the original, unmodified Brigadier argument tail.
//!
//! The dispatcher still belongs to Minecraft. It handles command routing,
//! permissions, redirects and network suggestions. Parse a mod-specific
//! expression in Rust without a JNI round trip for each word.
//!
//! ```
//! use fabric::server::brigadier::Input;
//!
//! let mut input = Input::new(r#"-rh -m "stone, dirt" -10 0 20"#);
//! let args = input.flags("rh", "m")?;
//! assert!(args.has('r') && args.has('h'));
//! assert_eq!(args.value('m').unwrap().value(), "stone, dirt");
//! assert_eq!(args.positionals()[0].parse::<i32>()?, -10);
//! # Ok::<_, fabric::server::brigadier::ParseError>(())
//! ```
mod flags;
mod input;

pub use flags::{Arguments, Flag, FlagKind, FlagWord};
pub use input::{ErrorKind, Input, ParseError, Token};

#[cfg(test)]
mod tests;

/// Replace the trailing range of a command's argument tail. The start is a
/// UTF-8 byte offset into the exact input received by the completion handler.
/// The dispatcher validates and converts the range to Brigadier UTF-16 units.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestions {
    start: usize,
    choices: Vec<String>,
    include_unchanged: bool,
}

impl Suggestions {
    pub fn replace(start: usize, choices: Vec<String>) -> Self {
        Self {
            start,
            choices,
            include_unchanged: false,
        }
    }

    /// Keep a choice even when its spelling already matches the selected
    /// text. Useful when another parser still offers that complete token.
    /// By default Brigadier omits a replacement that changes nothing.
    #[must_use]
    pub fn including_unchanged(mut self) -> Self {
        self.include_unchanged = true;
        self
    }

    /// Start at the current word, including its opening quote or bracket.
    pub fn word(raw: &str, choices: Vec<String>) -> Self {
        Self::replace(Input::new(raw).completion_start(), choices)
    }

    pub fn start(&self) -> usize {
        self.start
    }

    pub fn choices(&self) -> &[String] {
        &self.choices
    }

    pub(super) fn into_java(self, raw: &str) -> crate::Result<(i32, Vec<String>)> {
        use super::commands::invalid;
        let prefix = raw.get(..self.start).ok_or_else(invalid)?;
        // Zero selects legacy word/comma completion. Positive values encode
        // the replacement offset plus one in the existing JNI return value.
        let encoded = i32::try_from(prefix.encode_utf16().count() + 1).map_err(|_| invalid())?;
        // Tag 0b10 carries a nonzero offset with the same units as above.
        // Reserve 0b11 for invalid values, including the -1 failure sentinel.
        let offset = if self.include_unchanged {
            if encoded >= 1 << 30 {
                return Err(invalid());
            }
            encoded | i32::MIN
        } else {
            encoded
        };
        Ok((offset, self.choices))
    }
}
