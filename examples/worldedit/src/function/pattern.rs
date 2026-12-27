// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
mod apply;
mod choices;
mod repeating;
use super::{
    BlockCatalog,
    input::{Access, Argument, Parsed, Reader},
    parts,
};
use crate::{extent::clipboard::ClipboardHolder, math::BlockVector3 as Point};
use repeating::Repeating;
use std::sync::Arc;

use crate::{Error, Result};
use fabric::server::{blocks::StateId, commands::Context};

/// Xorshift64*, local to this edit. No shared RNG lock per voxel.
#[derive(Debug)]
pub(crate) struct Noise(u64);

impl Noise {
    pub fn new() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        Self(seed | 1)
    }

    #[cfg(test)]
    pub fn seeded(seed: u64) -> Self {
        Self(seed | 1)
    }

    pub fn sample(&mut self, scale: f64) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let n = self.0.wrapping_mul(2_685_821_657_736_338_717) >> 11;
        n as f64 * (scale / ((1u64 << 53) as f64))
    }
}

#[derive(Debug)]
pub(crate) enum Pattern {
    Clipboard(Repeating),
    Apply(Box<apply::Applying>),
    States {
        ids: Box<[StateId]>,
        noise: Noise,
    },
    Block(StateId),
    Tagged(StateId, Arc<[u8]>),
    Random {
        choices: Vec<(f64, Pattern)>,
        total: f64,
        noise: Noise,
    },
}

#[derive(Debug, PartialEq)]
pub(crate) struct Sample<'a> {
    pub state: StateId,
    pub tag: Option<&'a Arc<[u8]>>,
}
impl Sample<'_> {
    fn block(state: StateId) -> Self {
        Self { state, tag: None }
    }
}

impl Pattern {
    fn literal(Parsed { state, tag, .. }: Parsed) -> Self {
        if let Some(data) = tag {
            Self::Tagged(state, data)
        } else {
            Self::Block(state)
        }
    }

    fn single(
        blocks: &mut BlockCatalog,
        source: &mut Context,
        clipboard: Option<&ClipboardHolder>,
        input: &str,
        arg: &str,
        remaining: &mut usize,
        reader: &mut Reader,
    ) -> Result<Self> {
        if let Some(value) = input.strip_prefix('^') {
            if value.len() - value.trim_start_matches('^').len() >= 32 {
                return Err(Error::bad_value(
                    arg,
                    "Pattern is nested too deeply.",
                    "any pattern",
                ));
            }
            return apply::Applying::parse(value, arg, |input| {
                Self::single(blocks, source, clipboard, input, arg, remaining, reader)
            });
        }
        if input.starts_with("##") || input.starts_with('*') {
            return choices::choices(blocks, source, input, arg, remaining, reader);
        }
        if let Some(offset) = repeating::offset(input, arg)? {
            let holder = clipboard.ok_or_else(|| {
                Error::bad_value(
                    arg,
                    "Your clipboard is empty. Use //copy first.",
                    "any pattern",
                )
            })?;
            return Ok(Self::Clipboard(Repeating {
                data: Arc::clone(&holder.data),
                offset,
                air: blocks.state(source, "minecraft:air", arg)?,
            }));
        }
        reader
            .read(blocks, source, input, Argument::Pattern(arg))
            .map(Self::literal)
    }

    pub fn parse(
        blocks: &mut BlockCatalog,
        source: &mut Context,
        clipboard: Option<&ClipboardHolder>,
        input: &str,
        arg: &str,
        primary: Option<Point>,
    ) -> Result<Self> {
        Self::read(
            blocks,
            source,
            clipboard,
            input,
            arg,
            Reader::new(primary, Access::Pattern(None)),
        )
    }

    pub fn flora(
        blocks: &mut BlockCatalog,
        source: &mut Context,
        input: &'static str,
    ) -> Result<Self> {
        Self::read(
            blocks,
            source,
            None,
            input,
            "[density]",
            Reader::new(None, Access::Flora),
        )
    }

    fn read(
        blocks: &mut BlockCatalog,
        source: &mut Context,
        clipboard: Option<&ClipboardHolder>,
        input: &str,
        arg: &str,
        mut reader: Reader,
    ) -> Result<Self> {
        if input.is_empty() {
            return Err(Error::usage("Not enough arguments."));
        }
        let mut remaining = choices::MAX_STATES;
        // RandomPatternParser declines a lone component, even "1%stone".
        if parts(input).nth(1).is_none() {
            return Self::single(
                blocks,
                source,
                clipboard,
                input,
                arg,
                &mut remaining,
                &mut reader,
            );
        }
        let mut choices = Vec::new();
        let mut total = 0.;
        for component in parts(input) {
            let (weight, block) = match component.split_once('%') {
                Some((percent, name)) => {
                    let weight = percent
                        .parse::<f64>()
                        .ok()
                        .filter(|n| n.is_finite() && *n > 0.)
                        .ok_or_else(|| {
                            Error::bad_value(arg, "Weight must be positive", "any pattern")
                        })?;
                    (weight, name)
                }
                None => (1., component),
            };
            let parsed = Self::single(
                blocks,
                source,
                clipboard,
                block,
                arg,
                &mut remaining,
                &mut reader,
            )?;
            total += weight;
            choices.push((total, parsed));
        }
        Ok(Self::Random {
            choices,
            total,
            noise: Noise::new(),
        })
    }

    pub(crate) fn choose(choices: &mut [(f64, Pattern)], pick: f64) -> &mut Pattern {
        let i = choices.partition_point(|(cumulative, _)| *cumulative <= pick);
        let index = i.min(choices.len() - 1);
        &mut choices[index].1
    }

    pub fn reads_blocks(&self) -> bool {
        match self {
            Self::Apply(_) => true,
            Self::Random { choices, .. } => {
                choices.iter().any(|(_, pattern)| pattern.reads_blocks())
            }
            _ => false,
        }
    }

    pub(crate) fn sample_at(
        &mut self,
        at: Point,
        source: &mut Context,
        blocks: &mut BlockCatalog,
        before: Option<StateId>,
    ) -> Result<Sample<'_>> {
        self.sample_with(at, |apply| apply.sample(at, source, blocks, before))
    }

    #[cfg(test)]
    pub fn sample(&mut self, at: Point) -> Sample<'_> {
        self.sample_with(at, |_| {
            unreachable!("extent-dependent pattern without a source")
        })
        .expect("pure pattern")
    }

    fn sample_with(
        &mut self,
        at: Point,
        resolve: impl FnOnce(&mut apply::Applying) -> Result<StateId>,
    ) -> Result<Sample<'_>> {
        Ok(match self {
            Self::Apply(apply) => Sample::block(resolve(apply)?),
            Self::Block(block) => Sample::block(*block),
            Self::Tagged(state, tag) => Sample {
                state: *state,
                tag: Some(tag),
            },
            Self::Clipboard(pattern) => pattern.sample(at),
            Self::States { ids, noise } => {
                let index = noise.sample(ids.len() as f64) as usize;
                Sample::block(ids[index.min(ids.len() - 1)])
            }
            Self::Random {
                choices,
                total,
                noise,
            } => Self::choose(choices, noise.sample(*total)).sample_with(at, resolve)?,
        })
    }
}
