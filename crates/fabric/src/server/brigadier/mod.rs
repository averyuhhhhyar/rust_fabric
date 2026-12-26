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

pub use flags::{Arguments, Flag};
pub use input::{ErrorKind, Input, ParseError, Token};

#[cfg(test)]
mod tests;
