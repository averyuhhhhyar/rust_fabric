// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! TreeGeneratorFactory paints the first non-air voxel in each selected
//! column. Apply visits every voxel. FeatureGeneratorFactory samples density
//! for each voxel, including air. Each operation uses the current level.
use super::{Arguments, Call, Error, Geometry, Mask, Mode, Point, Region, Result, double};
use crate::{
    command::{
        feature::{self, Kind},
        layers::forest::{self, Trees},
    },
    function::Noise,
};

#[derive(Clone, Copy, Debug)]
enum Factory {
    Forest(f64),
    Feature(f64),
    Apply,
    Paint(f64),
}

#[derive(Clone, Debug)]
pub(super) struct Generator {
    geometry: Geometry,
    factory: Factory,
    key: String,
}

pub(super) fn density(args: &mut Arguments, default: f64) -> Result<f64> {
    if args.remaining() > 1 {
        double(args.required("[density]")?, "[density]", "any double")
    } else {
        Ok(default)
    }
}

impl Generator {
    pub(super) fn parse(
        call: &mut Call,
        args: &mut Arguments,
        geometry: Geometry,
        mode: Mode,
    ) -> Result<Self> {
        let factory = match (call.literal, mode) {
            ("forest", Mode::Paint(n)) => Factory::Forest(n),
            ("feature", _) => Factory::Feature(density(args, 5.)?),
            ("paint", Mode::Paint(n)) => Factory::Paint(n),
            ("apply", _) => Factory::Apply,
            _ => unreachable!("registered generator"),
        };
        let feature = matches!(factory, Factory::Feature(_));
        let desc = if feature {
            "configured feature type"
        } else {
            "tree type"
        };
        let raw = args.required("<type>")?;
        let keys = if feature {
            Kind::Feature.keys(call.source)?
        } else {
            forest::tree_keys(call.source)?
        };
        let key = feature::lookup(&keys, &raw.to_lowercase()).ok_or_else(|| {
            Error::bad_value(
                "<type>",
                format!("Not a valid {desc}: {raw}"),
                &format!("any {desc}"),
            )
        })?;
        Ok(Self {
            geometry,
            factory,
            key: key.to_owned(),
        })
    }

    pub(super) fn permission(&self) -> &'static str {
        match self.factory {
            Factory::Forest(_) => "worldedit:brush.forest",
            Factory::Feature(_) => "worldedit:brush.feature",
            Factory::Apply => "worldedit:brush.apply",
            Factory::Paint(_) => "worldedit:brush.paint",
        }
    }

    pub(super) fn description(&self) -> String {
        let operation = match self.factory {
            Factory::Forest(_) | Factory::Paint(_) => "scatter tree",
            Factory::Apply => "set tree",
            Factory::Feature(_) => "set feature",
        };
        format!("{operation} of type {}", self.key)
    }

    pub(super) fn apply(
        &self,
        call: &mut Call,
        origin: Point,
        radius: f64,
        mut mask: Option<&mut Mask>,
    ) -> Result<()> {
        let mode = match self.factory {
            Factory::Paint(density) | Factory::Forest(density) => Mode::Paint(density),
            Factory::Apply | Factory::Feature(_) => Mode::Apply,
        };
        let region = Region::prepare(call, self.geometry, mode, origin, radius)?;
        let pos = call.pos;
        let mut noise = Noise::new();
        if let Factory::Feature(density) = self.factory {
            if !(0.0..=100.).contains(&density) {
                return crate::command::feedback::illegal_argument(
                    call.source,
                    if density < 0. {
                        "density must be >= 0"
                    } else {
                        "density must be <= 1"
                    },
                );
            }
            call.edit(|session| {
                region.visit(|offset| {
                    let point = origin + offset;
                    if point.in_world(pos) && noise.sample(100.) <= density {
                        feature::place_masked(
                            Kind::Feature,
                            session,
                            point,
                            &self.key,
                            mask.as_deref_mut(),
                        )?;
                    }
                    Ok(())
                })
            })?;
        } else {
            let keys = forest::tree_keys(call.source)?;
            let trees = Trees::new(&self.key, &keys);
            call.edit(|session| {
                region.visit(|offset| {
                    let point = origin + offset;
                    if point.in_world(pos) {
                        trees.generate(session, point, pos, &mut noise, mask.as_deref_mut())?;
                    }
                    Ok(())
                })
            })?;
        }
        Ok(())
    }
}
