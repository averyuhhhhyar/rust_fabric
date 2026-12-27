// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Patterns select output states. Masks predicate existing states. Both
//! resolve names once on the server, then work against compact state IDs.
mod input;
pub mod mask;
mod pattern;

pub(crate) use input::legacy as legacy_block_input;
pub(crate) use mask::Mask;
pub(crate) use pattern::unweighted;
pub(crate) use pattern::{Noise, Pattern, Sample};

use crate::{Error, Result};
use fabric::server::{
    blocks::{StateId, StateTraits},
    commands::Context,
};
use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct BlockCatalog {
    names: HashMap<String, StateId>,
    states: HashMap<StateId, BlockInfo>,
}

pub(crate) struct BlockInfo {
    pub name: String,
    pub traits: StateTraits,
}

/// DefaultBlockParser uses Java String.trim() on the block specification.
/// Keep the untrimmed user input for unknown-block diagnostics.
fn block_spec(input: &str) -> &str {
    input.trim_matches(|c| c <= ' ')
}

impl BlockCatalog {
    pub fn state(&mut self, source: &mut Context, name: &str, arg: &str) -> Result<StateId> {
        let input = name;
        let name = block_spec(name);
        if name.is_empty() {
            return Err(Error::bad_value(
                arg,
                "Missing block type in ''",
                "any pattern",
            ));
        }
        let name = name.to_lowercase();
        if let Some(state) = self.names.get(&name) {
            return Ok(*state);
        }
        let Some(state) = source.block_state(&name)? else {
            let reason = invalid_state(source, &name, input)?;
            return Err(Error::bad_value(arg, reason, "any pattern"));
        };
        self.names.insert(name, state);
        Ok(state)
    }

    pub fn info(&mut self, source: &mut Context, state: StateId) -> Result<&BlockInfo> {
        use std::collections::hash_map::Entry;
        Ok(match self.states.entry(state) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let traits = source
                    .state_traits(state)?
                    .ok_or_else(|| Error::message("Unknown block state."))?;
                entry.insert(BlockInfo {
                    name: source.block_name(state)?,
                    traits,
                })
            }
        })
    }
}

fn invalid_state(source: &mut Context, name: &str, input: &str) -> Result<String> {
    let (block, properties) = split_state(name);
    if let Some(default) = source.block_state(block)? {
        let canonical = source.block_name(default)?;
        let (id, defaults) = split_state(&canonical);
        for entry in properties.split(',') {
            let Some((key, value)) = entry.split_once('=') else {
                continue;
            };
            if !defaults
                .split(',')
                .any(|prop| prop.split_once('=').is_some_and(|(k, _)| k == key))
            {
                return Ok(format!("Unknown property '{key}' for block '{id}'"));
            }
            if source.block_state(&format!("{block}[{entry}]"))?.is_none() {
                return Ok(format!("Unknown value '{value}' for property '{key}'"));
            }
        }
    }
    Ok(format!("Block name '{input}' was not recognized."))
}

pub(crate) fn split_state(name: &str) -> (&str, &str) {
    name.split_once('[').map_or((name, ""), |(block, states)| {
        (block, states.trim_end_matches(']'))
    })
}

/// Top-level commas separate components, while commas in properties and NBT
/// stay inside a single block specification.
fn parts(input: &str) -> impl ExactSizeIterator<Item = &str> {
    crate::util::string::split_outside_brackets(input, |c| c == ',').into_iter()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_specification_trims_java_control_space_only() {
        assert_eq!(block_spec("\0\t oak_log[axis=x] \r"), "oak_log[axis=x]");
        assert_eq!(block_spec("\u{2003}stone\u{2003}"), "\u{2003}stone\u{2003}");
        assert_eq!(block_spec(" stone glass "), "stone glass");
        assert_eq!(block_spec(" \t "), "");
    }

    #[test]
    fn delimiters_inside_strings_do_not_close_an_nbt_root() {
        let token = r#"chest{CustomName:"},[a,b"}"#;
        let list = format!("{token},stone");
        assert_eq!(parts(&list).collect::<Vec<_>>(), [token, "stone"]);
        assert_eq!(parts("stone,,").collect::<Vec<_>>(), ["stone", "", ""]);
    }

    #[test]
    fn multiline_properties_are_not_alternatives() {
        assert_eq!(
            parts("40%oak_stairs[facing=north,half=top],60%dirt").collect::<Vec<_>>(),
            ["40%oak_stairs[facing=north,half=top]", "60%dirt"]
        );
    }
}
