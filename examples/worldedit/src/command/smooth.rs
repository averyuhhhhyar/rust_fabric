// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! RegionCommands.smooth and snowSmooth. Resolve a compact per-state
//! classification once, then filter owned height fields on the Rust side.
use super::{Arguments, Call, arguments::integer};
use crate::{
    Error, Result, edit_session,
    function::{Mask, split_state},
    math::{
        BlockVector3 as Point,
        convolution::{HeightMapFilter, Kernel},
        height_map::{Fill, resample},
    },
    regions::CuboidRegion,
};
use fabric::server::blocks::StateId;
use std::collections::HashMap;

#[derive(Clone, Copy)]
struct Material {
    ground: bool,
    air: bool,
    liquid: bool,
    snow: Option<u8>,
}

struct Terrain {
    region: CuboidRegion,
    bounds: CuboidRegion,
    states: Vec<StateId>,
    materials: HashMap<StateId, Material>,
    air: StateId,
}

impl Terrain {
    fn read(
        call: &mut Call,
        region: CuboidRegion,
        mut mask: Option<&mut Mask>,
        snow: bool,
    ) -> Result<Self> {
        let region = region.bounded(call.pos);
        let bounds = if snow {
            CuboidRegion::new(region.min(), region.max() + Point::UP).bounded(call.pos)
        } else {
            region
        };
        let states = edit_session::read(call.source, bounds)?;
        let air = call.block("minecraft:air")?;
        let mut materials = HashMap::new();
        for state in states.iter().copied().chain([air]) {
            if let std::collections::hash_map::Entry::Vacant(entry) = materials.entry(state) {
                let ground = match &mut mask {
                    Some(filter) => filter.test(&mut call.state.blocks, call.source, state)?,
                    None => {
                        call.state
                            .blocks
                            .info(call.source, state)?
                            .traits
                            .legacy_solid
                    }
                };
                let info = call.state.blocks.info(call.source, state)?;
                let (kind, properties) = split_state(&info.name);
                let layers = if kind == "minecraft:snow" {
                    properties
                        .split(',')
                        .find_map(|s| s.strip_prefix("layers=")?.parse().ok())
                } else {
                    None
                };
                entry.insert(Material {
                    ground,
                    air: info.traits.air,
                    liquid: info.traits.liquid,
                    snow: layers,
                });
            }
        }
        Ok(Self {
            region,
            bounds,
            states,
            materials,
            air,
        })
    }

    fn state(&self, p: Point) -> StateId {
        self.bounds
            .index(p)
            .map_or(self.air, |index| self.states[index])
    }

    fn column(&self, index: usize) -> Point {
        let min = self.region.min();
        let width = self.region.size().x as usize;
        min + Point::new((index % width) as i32, 0, (index / width) as i32)
    }

    fn height(&self, index: usize, snow: bool) -> f32 {
        let mut p = self.column(index);
        let base = p.y;
        for y in (base..=self.region.max().y).rev() {
            p.y = y;
            if self.materials[&self.state(p)].ground {
                break;
            }
        }
        if !snow {
            return p.y as f32;
        }
        if let Some(layers) = self.materials[&self.state(p + Point::UP)].snow {
            return (p.y + 1) as f32 + (f32::from(layers) - 1.) / 8.;
        }
        if self.materials[&self.state(p)].air {
            p.y as f32
        } else {
            (p.y + 1) as f32
        }
    }

    fn filter(
        &self,
        iterations: i32,
        snow: bool,
        kernel_radius: usize,
    ) -> Result<(Vec<f32>, Vec<f32>)> {
        let width = self.region.size().x as usize;
        let depth = self.region.size().z as usize;
        let size = width * depth;
        let original: Vec<_> = (0..size).map(|i| self.height(i, snow)).collect();
        let mut filtered = original.clone();
        let kernel = Kernel::gaussian(kernel_radius, 1.).expect("constant Gaussian kernel");
        let smoother = HeightMapFilter::new(&kernel);
        for _ in 0..iterations {
            let mut next = smoother
                .filter(&filtered, width, depth, if snow { 0. } else { 0.5 })
                .ok_or_else(|| Error::message("Invalid height map."))?;
            if !snow {
                for value in &mut next {
                    *value = value.floor();
                }
            }
            // Once a pass is a fixed point further passes cannot change it.
            if next == filtered {
                break;
            }
            filtered = next;
        }
        if snow {
            for sample in &mut filtered {
                *sample += 0.0625;
            }
        }
        Ok((original, filtered))
    }
}

/// Piston skips an optional positional when its converter rejects the
/// current token and there is another positional to try. Only //smooth
/// has a positional mask. //snowsmooth accepts its mask via -m.
fn iterations(args: &mut Arguments, snow: bool) -> Result<i32> {
    if !snow
        && args
            .peek()
            .is_some_and(|word| crate::util::numbers::integer(word).is_none())
    {
        return Ok(1);
    }
    args.integer("[iterations]", 1)
}

pub(super) fn run(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let snow = call.literal == "/snowsmooth";
    let iterations = iterations(args, snow)?;
    let (snow_depth, mut mask) = if snow {
        let blocks = args
            .option('l')
            .map_or(Ok(1), |s| integer(s, "[-l <snowBlockCount>]"))?;
        let mask = args
            .option('m')
            .map(|value| call.mask(value, "[-m <mask>]"))
            .transpose()?;
        (Some(blocks), mask)
    } else {
        (
            None,
            args.next()
                .map(|value| call.mask(value, "[mask]"))
                .transpose()?,
        )
    };
    args.finish()?;
    // HeightMap and SnowHeightMap both use the full X/Z rectangle,
    // including columns outside the selected shape.
    let region = call.selection()?.bounds;
    let changed = apply(call, region, iterations, snow_depth, mask.as_mut(), None, 5)?;
    let subject = if snow { "Snow" } else { "Terrain" };
    call.info(format!(
        "{subject}'s height map smoothed. {changed} blocks changed."
    ))
}

pub(super) fn apply(
    call: &mut Call,
    region: CuboidRegion,
    iterations: i32,
    snow_depth: Option<i32>,
    ground: Option<&mut Mask>,
    mut destination: Option<&mut Mask>,
    kernel_radius: usize,
) -> Result<usize> {
    let snow = snow_depth.is_some();
    let terrain = Terrain::read(call, region, ground, snow)?;
    let (input, output) = terrain.filter(iterations, snow, kernel_radius)?;
    let mut snow_ids = [terrain.air; 9];
    if snow {
        snow_ids[0] = call.block("minecraft:snow_block")?;
        for (n, id) in snow_ids.iter_mut().enumerate().skip(1) {
            *id = call.block(&format!("minecraft:snow[layers={n}]"))?;
        }
    }
    let max = terrain.region.max().y as f32;
    let mut changed = 0usize;
    call.edit(|edit| {
        let mut column = Vec::new();
        for (index, (old, new)) in input.into_iter().zip(output).enumerate() {
            let mut p = terrain.column(index);
            let mut top = p;
            top.y = old.floor() as i32;
            let liquid = terrain.materials[&terrain.state(top)].liquid;
            resample(p.y, old, new.min(max), snow_depth, liquid, |y, fill| {
                p.y = y;
                let state = match fill {
                    Fill::Copy(from) => terrain.state(Point::new(p.x, from, p.z)),
                    Fill::Air => terrain.air,
                    Fill::SnowBlock => snow_ids[0],
                    Fill::SnowLayer(n) => snow_ids[usize::from(n)],
                };
                let before = terrain.state(p);
                if snow {
                    column.push((p, before, state));
                } else {
                    edit.queue_masked(p, state, Some(before), None, destination.as_deref_mut())?;
                }
                // HeightMap counts attempted writes even under a global mask.
                changed += 1;
                Ok(())
            })?;
            if snow {
                // MultiStageReorder clears existing layers before changing
                // support and places new snow last. Reversing that sequence
                // likewise restores solid support before the old snow on undo.
                edit.set_column(&mut column, destination.as_deref_mut(), |before, after| {
                    snow_stage(
                        terrain.materials[&before].snow.is_some(),
                        snow_ids[1..].contains(&after),
                    )
                })?;
            }
        }
        Ok(())
    })?;
    Ok(changed)
}

fn snow_stage(was_layer: bool, is_layer: bool) -> u8 {
    if is_layer {
        2
    } else if was_layer {
        0
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snow_and_support_replay_in_survival_order() {
        let mut writes = [
            ("support", false, false),
            ("lower cap", false, true),
            ("remove upper cap", true, false),
        ];
        writes.sort_by_key(|&(_, before, after)| snow_stage(before, after));
        assert_eq!(
            writes.map(|(name, _, _)| name),
            ["remove upper cap", "support", "lower cap"]
        );
        writes.reverse();
        assert_eq!(
            writes.map(|(name, _, _)| name),
            ["lower cap", "support", "remove upper cap"]
        );
    }
    #[test]
    fn the_mask_may_be_the_only_positional_argument() {
        for name in ["stone", "bad", "grass_block,dirt"] {
            let mut args = Arguments::parse([name], Default::default()).unwrap();
            assert_eq!(iterations(&mut args, false).unwrap(), 1);
            assert_eq!(args.next(), Some(name));
            let mut args = Arguments::parse([name], Default::default()).unwrap();
            assert!(iterations(&mut args, true).is_err());
        }
        let mut args = Arguments::parse(["2", "stone"], Default::default()).unwrap();
        assert_eq!(iterations(&mut args, false).unwrap(), 2);
        assert_eq!(args.next(), Some("stone"));
    }
}
