// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
mod state;
use super::{BlockCatalog, BlockInfo, parts, split_state};
use crate::{Error, Result};
use fabric::java::Java;
use fabric::server::{blocks::StateId, commands::Context};
pub(super) use state::resolve_properties;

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

#[fabric::java_method(class = "dev.rustfabric.worldedit.MaterialMasks", name = "solid")]
fn solid(java: &mut Java, state: i32) -> fabric::Result<bool> {}

#[fabric::java_method(class = "dev.rustfabric.worldedit.MaterialMasks", name = "fullCube")]
fn full_cube(java: &mut Java, state: i32) -> fabric::Result<bool> {}

#[derive(Debug)]
enum Predicate {
    Existing,
    Air,
    Solid,
    FullCube,
    State(Box<state::StateMask>),
    Blocks(Vec<BlockMatch>),
}

#[derive(Debug)]
struct BlockMatch {
    id: String,
    properties: Vec<String>,
}

impl Predicate {
    fn matches(&mut self, info: &BlockInfo, source: &mut Context, state: StateId) -> Result<bool> {
        Ok(match self {
            Self::Existing => !info.traits.air,
            Self::Air => info.traits.air,
            // StateTraits::legacy_solid describes the placed state. These two
            // predicates use the type's default state, even for double slabs.
            Self::Solid => source.with_java(|java| solid(java, state.raw()))?,
            Self::FullCube => source.with_java(|java| full_cube(java, state.raw()))?,
            Self::State(mask) => mask.matches(info, source, state)?,
            Self::Blocks(blocks) => blocks
                .iter()
                .any(|b| matches_type(info, &b.id, &b.properties)),
        })
    }
}

fn matches_type(info: &BlockInfo, id: &str, properties: &[String]) -> bool {
    let (block, values) = split_state(&info.name);
    block == id
        && properties
            .iter()
            .all(|expected| values.split(',').any(|v| v == expected))
}

#[derive(Debug)]
pub(crate) struct Mask {
    pub(crate) filter: Option<Box<crate::command::spatial::Filter>>,
    // Intersect space-separated terms. Negation applies to the whole
    // comma-separated block list inside a term, never just the first block.
    terms: Vec<(bool, Predicate)>,
    // -1 is unobserved. Only the first encounter with a state needs metadata.
    cache: Vec<i8>,
}

impl Mask {
    pub(crate) fn positioned(filter: crate::command::spatial::Filter) -> Self {
        Self {
            filter: Some(Box::new(filter)),
            terms: Vec::new(),
            cache: Vec::new(),
        }
    }
    pub fn parse(
        blocks: &mut BlockCatalog,
        source: &mut Context,
        input: &str,
        arg: &str,
        primary: Option<crate::math::BlockVector3>,
    ) -> Result<Self> {
        let mut reader = super::input::Reader::new(primary, super::input::Access::Mask);
        Self::parse_with(input, arg, |spec, term| {
            let parsed = reader.read(
                blocks,
                source,
                spec,
                super::input::Argument::Mask(arg, term),
            )?;
            let name = &blocks.info(source, parsed.state)?.name;
            let (id, all) = split_state(name);
            Ok(BlockMatch {
                id: id.to_owned(),
                properties: parsed.fixed.unwrap_or_else(|| {
                    all.split(',')
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                        .collect()
                }),
            })
        })
    }

    fn parse_with(
        input: &str,
        arg: &str,
        mut resolve: impl FnMut(&str, &str) -> Result<BlockMatch>,
    ) -> Result<Self> {
        let no_match =
            |name: &str| Error::bad_value(arg, format!("No match for '{name}'."), "any mask");
        let mut terms = Vec::new();
        for term in input.split(' ').filter(|s| !s.is_empty()) {
            let spec = term.trim_start_matches('!');
            let negate = (term.len() - spec.len()) % 2 == 1;
            let predicate = match spec {
                "" => return Err(Error::bad_value(arg, "Cannot negate nothing!", "any mask")),
                "#existing" => Predicate::Existing,
                "#air" => Predicate::Air,
                "#solid" => Predicate::Solid,
                "#fullcube" => Predicate::FullCube,
                _ if (spec.starts_with("^[") || spec.starts_with("^=[")) && spec.ends_with(']') => {
                    let strict = spec.starts_with("^=");
                    let body = &spec[2 + usize::from(strict)..spec.len() - 1];
                    Predicate::State(Box::new(state::StateMask::parse(body, strict, arg)?))
                }
                _ => {
                    let mut blocks = Vec::new();
                    for block in parts(spec) {
                        blocks.push(resolve(block, spec)?);
                    }
                    Predicate::Blocks(blocks)
                }
            };
            terms.push((negate, predicate));
        }
        if terms.is_empty() {
            return Err(no_match(input));
        }
        Ok(Self {
            filter: None,
            terms,
            cache: Vec::new(),
        })
    }

    fn evaluate(&mut self, mut test: impl FnMut(&mut Predicate) -> Result<bool>) -> Result<bool> {
        for (negate, predicate) in &mut self.terms {
            if test(predicate)? == *negate {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub fn test(
        &mut self,
        blocks: &mut BlockCatalog,
        source: &mut Context,
        state: StateId,
    ) -> Result<bool> {
        if self.filter.is_some() {
            return Err(Error::message("This mask requires a position."));
        }
        let index = state.raw() as usize;
        if let Some(&cached) = self.cache.get(index)
            && cached >= 0
        {
            return Ok(cached != 0);
        }
        let info = blocks.info(source, state)?;
        let accepted = self.evaluate(|predicate| predicate.matches(info, source, state))?;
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
    fn parse(input: &str) -> Result<Mask> {
        Mask::parse_with(input, "<mask>", |name, term| match split_state(name).0 {
            "stone" | "glass" | "oak_slab" => {
                let (id, values) = split_state(name);
                Ok(BlockMatch {
                    id: format!("minecraft:{id}"),
                    properties: values
                        .split(',')
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                        .collect(),
                })
            }
            _ => Err(Error::bad_value(
                "<mask>",
                format!("No match for '{term}'."),
                "any mask",
            )),
        })
    }

    #[test]
    fn material_terms_are_exact_and_short_circuit() {
        let mut mask = parse("  #air  !#solid !!#fullcube #existing  ").unwrap();
        assert!(matches!(
            mask.terms.as_slice(),
            [
                (false, Predicate::Air),
                (true, Predicate::Solid),
                (false, Predicate::FullCube),
                (false, Predicate::Existing)
            ]
        ));
        let mut calls = 0;
        assert!(
            !mask
                .evaluate(|_| {
                    calls += 1;
                    Ok(false)
                })
                .unwrap()
        );
        assert_eq!(calls, 1);
        for bad in ["#AIR", "#air,#solid", "#ex", "#all", " ", "!"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn negation_wraps_the_whole_block_list_inside_one_term() {
        let mut mask = parse("!stone,glass oak_slab[type=double,waterlogged=false]").unwrap();
        let [
            (true, Predicate::Blocks(first)),
            (false, Predicate::Blocks(second)),
        ] = mask.terms.as_slice()
        else {
            panic!("expected negated list and slab");
        };
        assert_eq!(first.len(), 2);
        assert_eq!(second[0].properties, ["type=double", "waterlogged=false"]);
        let mut values = [false, true].into_iter();
        assert!(mask.evaluate(|_| Ok(values.next().unwrap())).unwrap());
        assert!(!mask.evaluate(|_| Ok(true)).unwrap());
        let Error::Invalid { reason, .. } = parse("!stone,bad").unwrap_err() else {
            panic!("expected invalid block list")
        };
        assert_eq!(reason, "No match for 'stone,bad'.");
    }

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
        let matching = |prop: &str| matches_type(&info, "minecraft:oak_stairs", &[prop.to_owned()]);
        assert!(matching("half=top"));
        assert!(!matching("facing=north"));
    }
}
