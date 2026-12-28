// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! SmoothBrush and SnowSmoothBrush sample ten extra blocks above the
//! brush. Their ground filter is independent of the brush's write mask.
use super::{Arguments, Call, Mask, PRIMARY, Point, Result, double, integer, span, unbind_hint};
use crate::{command::smooth, regions::CuboidRegion};

#[derive(Debug)]
pub(super) struct Smoother {
    iterations: i32,
    snow_depth: Option<i32>,
    ground: Option<Mask>,
}

fn bounds(center: Point, size: f64) -> CuboidRegion {
    let lo = size.ceil() as i32;
    let hi = size.floor() as i32;
    CuboidRegion::new(
        center - Point::new(lo, lo, lo),
        center + Point::new(hi, hi.saturating_add(10), hi),
    )
}

impl Smoother {
    pub(super) fn parse(call: &mut Call, args: &mut Arguments) -> Result<(Self, f64)> {
        let snow = call.literal == "snowsmooth";
        let radius = if !snow && args.peek().is_some_and(|s| s.parse::<f64>().is_err()) {
            2.
        } else {
            double(args.next().unwrap_or("2"), "[radius]", "any double")?
        };
        let iterations = if !snow
            && args
                .peek()
                .is_some_and(|s| crate::util::numbers::integer(s).is_none())
        {
            4
        } else {
            args.integer("[iterations]", 4)?
        };
        let (snow_depth, ground) = if snow {
            let depth = args
                .option('l')
                .map_or(Ok(1), |s| integer(s, "[-l <snowBlockCount>]"))?;
            (
                Some(depth),
                args.option('m')
                    .map(|s| call.mask_at(s, "[-m <mask>]"))
                    .transpose()?,
            )
        } else {
            (
                None,
                args.next().map(|s| call.mask_at(s, "[mask]")).transpose()?,
            )
        };
        Ok((
            Self {
                iterations,
                snow_depth,
                ground,
            },
            radius,
        ))
    }

    pub(super) fn permission(&self) -> &'static str {
        if self.snow_depth.is_some() {
            "worldedit:brush.snowsmooth"
        } else {
            "worldedit:brush.smooth"
        }
    }

    pub(super) fn apply(
        &mut self,
        call: &mut Call,
        center: Point,
        size: f64,
        mask: Option<&mut Mask>,
    ) -> Result<()> {
        call.prepare_tool(self.ground.as_mut())?;
        let kernel_radius = if self.snow_depth.is_some() { 10 } else { 5 };
        smooth::apply(
            call,
            bounds(center, size),
            self.iterations,
            self.snow_depth,
            self.ground.as_mut(),
            mask,
            kernel_radius,
        )?;
        Ok(())
    }

    pub(super) fn report(&self, call: &mut Call, radius: f64) -> Result<()> {
        let title = if self.snow_depth.is_some() {
            "SnowSmooth brush equipped ("
        } else {
            "Smooth brush equipped ("
        };
        let radius = (radius as i32).to_string();
        let iterations = self.iterations.to_string();
        let mut spans = vec![
            span(title, PRIMARY),
            span(&radius, PRIMARY),
            span(" x ", PRIMARY),
            span(&iterations, PRIMARY),
            span("x using ", PRIMARY),
            span(
                if self.ground.is_some() {
                    "filter"
                } else {
                    "any block"
                },
                PRIMARY,
            ),
        ];
        if let Some(depth) = self.snow_depth {
            let depth = depth.to_string();
            spans.extend([
                span("), ", PRIMARY),
                span(&depth, PRIMARY),
                span(" snow blocks.", PRIMARY),
            ]);
            call.source.reply_styled(&spans)?;
            return Ok(());
        }
        spans.push(span(").", PRIMARY));
        call.source.reply_styled(&spans)?;
        unbind_hint(call)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fractional_sampling_extends_ten_above_the_high_endpoint() {
        let region = bounds(Point::new(-5, 42, -6), 2.5);
        assert_eq!(region.min(), Point::new(-8, 39, -9));
        assert_eq!(region.max(), Point::new(-3, 54, -4));
    }
}
