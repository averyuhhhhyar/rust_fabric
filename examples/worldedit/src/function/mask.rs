// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
use super::{BlockCatalog, BlockInfo, parts, split_state};
use crate::{Error, Result};
use fabric::server::{blocks::StateId, commands::Context};

pub(crate) fn tail(input: &str) -> (&str, &str) {
    let blocks = crate::util::string::split_outside_brackets(input, |c| c == ',');
    let token = blocks.last().copied().unwrap_or_default();
    let prefix = &input[..input.len() - token.len()];
    (prefix, token)
}

/// Complete only the final block token. Commas inside block properties or
/// quoted NBT belong to the block, including an unfinished final construct.
pub fn suggestions(input: &str, complete: impl Fn(&str) -> Vec<String>) -> Vec<String> {
    let (prefix, token) = tail(input);
    let mut suggestions = complete(token);
    if !prefix.is_empty() {
        for text in &mut suggestions {
            text.insert_str(0, prefix);
        }
    }
    suggestions
}

#[derive(Debug)]
enum Predicate {
    Any,
    Existing,
    Type { id: String, properties: Vec<String> },
}

impl Predicate {
    fn matches(&self, info: &BlockInfo) -> bool {
        match self {
            Self::Any => true,
            Self::Existing => !info.traits.air,
            Self::Type { id, properties } => {
                let (block, values) = split_state(&info.name);
                block == id
                    && properties
                        .iter()
                        .all(|expected| values.split(',').any(|v| v == expected))
            }
        }
    }
}

#[derive(Debug)]
pub(crate) struct Mask {
    alternatives: Vec<(bool, Predicate)>,
    // -1 is unobserved. Only the first encounter with a state needs metadata.
    cache: Vec<i8>,
}

impl Mask {
    pub fn parse(
        blocks: &mut BlockCatalog,
        source: &mut Context,
        input: &str,
        arg: &str,
    ) -> Result<Self> {
        let mut alternatives = Vec::new();
        for part in parts(input) {
            let spec = part.trim_start_matches('!');
            let negate = (part.len() - spec.len()) % 2 == 1;
            let predicate = match spec {
                "#existing" | "#ex" => Predicate::Existing,
                "#all" => Predicate::Any,
                _ => {
                    let id = blocks
                        .state(source, spec, arg)
                        .map_err(|error| match error {
                            // BlocksMaskParser lets MaskFactory report an unmatched component.
                            Error::Invalid { .. } => {
                                Error::bad_value(arg, format!("No match for '{spec}'."), "any mask")
                            }
                            error => error,
                        })?;
                    let info = blocks.info(source, id)?;
                    let (_, values) = split_state(super::block_spec(spec));
                    let properties = values
                        .split(',')
                        .filter(|s| !s.is_empty())
                        .map(str::to_lowercase)
                        .collect();
                    Predicate::Type {
                        id: split_state(&info.name).0.to_owned(),
                        properties,
                    }
                }
            };
            alternatives.push((negate, predicate));
        }
        Ok(Self {
            alternatives,
            cache: Vec::new(),
        })
    }

    pub fn test(
        &mut self,
        blocks: &mut BlockCatalog,
        source: &mut Context,
        state: StateId,
    ) -> Result<bool> {
        let index = state.raw() as usize;
        if let Some(&cached) = self.cache.get(index)
            && cached >= 0
        {
            return Ok(cached != 0);
        }
        let info = blocks.info(source, state)?;
        let accepted = self
            .alternatives
            .iter()
            .any(|(negate, predicate)| predicate.matches(info) != *negate);
        if self.cache.len() <= index {
            self.cache.resize(index + 1, -1);
        }
        self.cache[index] = i8::from(accepted);
        Ok(accepted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fabric::server::blocks::StateTraits;
    #[test]
    fn mask_suggestions_keep_negation_properties_and_nbt() {
        for prefix in [
            "",
            "!stone,",
            "chest{CustomName:'a,b'},",
            "oak_stairs[facing=north,half=bottom],",
        ] {
            let input = format!("{prefix}oak_stairs[facing=north,");
            let output = suggestions(&input, |token| {
                assert_eq!(token, "oak_stairs[facing=north,");
                vec![format!("{token}half=")]
            });
            assert_eq!(output, [format!("{input}half=")]);
        }
    }

    #[test]
    fn unspecified_properties_are_wildcards() {
        let info = BlockInfo {
            name: "minecraft:oak_stairs[facing=east,half=top]".to_owned(),
            traits: StateTraits {
                air: false,
                legacy_solid: true,
                liquid: false,
                block_entity: false,
            },
        };
        let matching = |prop: &str| {
            Predicate::Type {
                id: "minecraft:oak_stairs".to_owned(),
                properties: vec![prop.to_owned()],
            }
            .matches(&info)
        };
        assert!(matching("half=top"));
        assert!(!matching("facing=north"));
    }
}
