// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! UtilityCommands.green and thaw sample each column from the top down,
//! stopping before the lower endpoint. Snow uses a different footprint.
pub(super) mod snow;
use super::{
    Arguments, Call,
    arguments::double,
    feedback::{PURPLE, span},
    nearby::height,
};
use crate::{
    Result, edit_session, function::split_state, math::BlockVector3 as Point,
    regions::CuboidRegion, settings,
};
use fabric::server::blocks::StateId;
use std::collections::{HashMap, hash_map::Entry};

#[derive(Clone, Copy)]
enum Operation {
    Green { grass: StateId, coarse: bool },
    Thaw { air: StateId, water: StateId },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Surface {
    Skip,
    Stop,
    Replace(StateId),
}

impl Operation {
    fn surface(self, id: &str, air: bool, solid: bool) -> Surface {
        match self {
            Self::Green { grass, coarse } => match id {
                "minecraft:dirt" => Surface::Replace(grass),
                "minecraft:coarse_dirt" if coarse => Surface::Replace(grass),
                "minecraft:water" | "minecraft:lava" => Surface::Stop,
                _ if solid => Surface::Stop,
                _ => Surface::Skip,
            },
            Self::Thaw { air: empty, water } => match id {
                "minecraft:ice" => Surface::Replace(water),
                "minecraft:snow" => Surface::Replace(empty),
                _ if air => Surface::Skip,
                _ => Surface::Stop,
            },
        }
    }
}

fn dimensions(
    first: Option<&str>,
    second: Option<&str>,
    default_height: i32,
) -> Result<(f64, i32)> {
    let (size, vertical) = match double(first.unwrap_or("10"), "[size]", "any double") {
        Ok(size) => (size, second),
        // Piston retries an unmatched optional size against the next
        // parameter. A lone malformed value is a height conversion error.
        Err(_) if second.is_none() => (10., first),
        Err(error) => return Err(error),
    };
    Ok((size.max(1.), height(vertical, default_height)?.max(1)))
}

fn area(call: &mut Call, args: &mut Arguments) -> Result<(Point, f64, i32)> {
    let first = args.next();
    let second = args.next();
    let config = settings::load(call.source)?;
    let (size, height) = dimensions(first, second, config.vertical_height)?;
    args.finish()?;
    config.check_radius(size)?;
    Ok((call.origin()?, size, height))
}

fn scan_columns(
    bounds: CuboidRegion,
    center: Point,
    radius: f64,
    mut visit: impl FnMut(Point, usize) -> Result<bool>,
) -> Result<()> {
    let min = bounds.min();
    let max = bounds.max();
    let size = bounds.size();
    let stride = size.x as usize * size.z as usize;
    for x in min.x..=max.x {
        for z in min.z..=max.z {
            if (Point::new(x, center.y, z) - center).squared_length() > radius * radius {
                continue;
            }
            let column = ((z - min.z) as usize) * size.x as usize + (x - min.x) as usize;
            for y in (min.y + 1..=max.y).rev() {
                let index = column + (y - min.y) as usize * stride;
                if !visit(Point::new(x, y, z), index)? {
                    break;
                }
            }
        }
    }
    Ok(())
}

pub(super) fn run(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let (mut origin, size, height) = area(call, args)?;
    origin.y = origin.y.clamp(call.pos.min_y, call.pos.max_y);
    let reach = size.ceil() as i32;
    let delta = Point::new(reach, height, reach);
    let bounds = CuboidRegion::new(origin - delta, origin + delta).bounded(call.pos);
    let (operation, message) = if call.literal == "green" {
        (
            Operation::Green {
                grass: call.block("grass_block")?,
                coarse: args.flag('f'),
            },
            " blocks have been greened.",
        )
    } else {
        (
            Operation::Thaw {
                air: call.block("air")?,
                water: call.block("water")?,
            },
            " blocks have been thawed.",
        )
    };
    let states = edit_session::read(call.source, bounds)?;
    let mut types = HashMap::new();
    for &state in &states {
        if let Entry::Vacant(entry) = types.entry(state) {
            let info = call.state.blocks.info(call.source, state)?;
            entry.insert(operation.surface(
                split_state(&info.name).0,
                info.traits.air,
                info.traits.legacy_solid,
            ));
        }
    }
    let count = call.edit(|session| {
        scan_columns(bounds, origin, size, |point, index| {
            let state = states[index];
            match types[&state] {
                Surface::Skip => return Ok(true),
                Surface::Stop => {}
                Surface::Replace(next) => session.set_known(point, next, Some(state))?,
            }
            Ok(false)
        })
    })?;
    call.source
        .reply_styled(&[span(&count.to_string(), PURPLE), span(message, PURPLE)])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn optional_size_falls_back_to_the_height_converter() {
        assert_eq!(dimensions(None, None, 256).unwrap(), (10., 256));
        assert_eq!(
            dimensions(Some("default-vertical-height"), None, 8).unwrap(),
            (10., 8)
        );
        assert_eq!(dimensions(Some("-2"), Some("0"), 4).unwrap(), (1., 1));
        assert!(
            matches!(dimensions(Some("1.2.3"),None,4),Err(crate::Error::Invalid{arg, ..}) if arg=="[height]")
        );
    }

    #[test]
    fn green_skips_plants_but_thaw_stops_at_the_first_non_air_block() {
        let grass = StateId::from_raw(1).unwrap();
        let water = StateId::from_raw(2).unwrap();
        let air = StateId::from_raw(0).unwrap();
        let green = Operation::Green {
            grass,
            coarse: false,
        };
        let coarse = Operation::Green {
            grass,
            coarse: true,
        };
        let thaw = Operation::Thaw { air, water };
        assert_eq!(
            green.surface("minecraft:poppy", false, false),
            Surface::Skip
        );
        assert_eq!(
            green.surface("minecraft:water", false, false),
            Surface::Stop
        );
        assert_eq!(
            green.surface("minecraft:dirt", false, true),
            Surface::Replace(grass)
        );
        assert_eq!(
            green.surface("minecraft:coarse_dirt", false, true),
            Surface::Stop
        );
        assert_eq!(
            coarse.surface("minecraft:coarse_dirt", false, true),
            Surface::Replace(grass)
        );
        assert_eq!(thaw.surface("minecraft:poppy", false, false), Surface::Stop);
        assert_eq!(
            thaw.surface("minecraft:ice", false, true),
            Surface::Replace(water)
        );
        assert_eq!(
            thaw.surface("minecraft:snow", false, false),
            Surface::Replace(air)
        );
        assert_eq!(
            thaw.surface("minecraft:snow_block", false, true),
            Surface::Stop
        );
    }

    #[test]
    fn circle_is_inclusive_and_the_first_y_is_excluded() {
        let bounds = CuboidRegion::new(Point::new(-2, -1, -2), Point::new(2, 1, 2));
        for (radius, columns) in [(1., 5), (1.5, 9), (2., 13)] {
            let mut points = Vec::new();
            scan_columns(bounds, Point::ZERO, radius, |p, index| {
                assert_eq!(bounds.index(p), Some(index));
                points.push(p);
                Ok(true)
            })
            .unwrap();
            assert_eq!(points.len(), columns * 2);
            assert!(
                points
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .all(|pair| pair[0].y == 1 && pair[1].y == 0)
            );
        }
    }
}
