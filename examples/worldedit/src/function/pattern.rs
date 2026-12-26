// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
use super::{BlockCatalog, parts};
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
    Block(StateId),
    Random {
        choices: Vec<(f64, StateId)>,
        total: f64,
        noise: Noise,
    },
}

impl Pattern {
    pub fn parse(
        blocks: &mut BlockCatalog,
        source: &mut Context,
        input: &str,
        arg: &str,
    ) -> Result<Self> {
        if input.is_empty() {
            return Err(Error::usage("Not enough arguments."));
        }
        // RandomPatternParser declines a lone component, even "1%stone".
        if parts(input).nth(1).is_none() {
            return Ok(Self::Block(blocks.state(source, input, arg)?));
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
            let id = blocks.state(source, block, arg)?;
            total += weight;
            choices.push((total, id));
        }
        Ok(Self::Random {
            choices,
            total,
            noise: Noise::new(),
        })
    }

    pub fn next(&mut self) -> StateId {
        match self {
            Self::Block(block) => *block,
            Self::Random {
                choices,
                total,
                noise,
            } => {
                let pick = noise.sample(*total);
                let i = choices.partition_point(|(cumulative, _)| *cumulative <= pick);
                choices[i.min(choices.len() - 1)].1
            }
        }
    }
}
