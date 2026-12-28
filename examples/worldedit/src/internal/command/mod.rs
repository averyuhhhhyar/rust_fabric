// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! WorldEdit's command lexer and completion ranges use Java UTF-16 offsets.
mod command_arg_parser;
mod command_util;

pub(crate) use command_arg_parser::activate;
pub use command_arg_parser::{ExtractedArg, ParseError, escape, parse, quote};
pub use command_util::{Suggestion, fix_suggestions};
pub(crate) use command_util::{literal_key, longer_prefix};
