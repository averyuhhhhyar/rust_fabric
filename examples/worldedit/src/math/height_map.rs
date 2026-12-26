// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! HeightMap.apply and SnowHeightMap.applyChanges. Keep resampling order
//! separate from the world writes, including the asymmetric snow thresholds.
use crate::Result;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Fill {
    Copy(i32),
    Air,
    SnowBlock,
    SnowLayer(u8),
}

/// Compute a column's new Y coordinates. Only growing columns skip liquids.
/// Both WorldEdit algorithms retain the original top block explicitly;
/// SnowHeightMap replaces it with a fractional snow layer instead.
pub(crate) fn resample(
    base: i32,
    current: f32,
    target: f32,
    snow_depth: Option<i32>,
    liquid: bool,
    mut write: impl FnMut(i32, Fill) -> Result<()>,
) -> Result<()> {
    let snow = snow_depth.is_some();
    if snow && current == base as f32 || !snow && target == current {
        return Ok(());
    }
    let grow = target >= current;
    if grow && liquid {
        return Ok(());
    }

    let top = target.floor() as i32;
    let old_top = current.floor() as i32;
    let cap = if snow {
        Fill::SnowLayer(((target - target.floor()) * 8.) as u8 + 1)
    } else {
        Fill::Copy(old_top)
    };
    let scale = f64::from(current - base as f32) / f64::from(target - base as f32);
    // The upward loop is inclusive of the top snow block below the cap.
    let snow_start = snow_depth.map(|layers| {
        let height = if grow { target - 1. } else { target };
        (height - base as f32 - layers as f32).floor() as i32
    });
    let sample = |y: i32| {
        let offset = y - base;
        if snow_start.is_some_and(|start| offset >= start) {
            Fill::SnowBlock
        } else {
            Fill::Copy(base + (f64::from(offset) * scale).floor() as i32)
        }
    };
    if grow {
        write(top, cap)?;
        for y in (base..top).rev() {
            write(y, sample(y))?;
        }
    } else {
        for y in base..top {
            write(y, sample(y))?;
        }
        write(top, cap)?;
        for y in top + 1..=old_top {
            write(y, Fill::Air)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Fill::*, *};

    fn column(current: f32, target: f32, snow: Option<i32>, liquid: bool) -> Vec<(i32, Fill)> {
        let mut rows = Vec::new();
        resample(-2, current, target, snow, liquid, |y, state| {
            rows.push((y, state));
            Ok(())
        })
        .unwrap();
        rows
    }

    #[test]
    fn scale_preserves_the_top_and_uses_bottom_relative_offsets() {
        assert_eq!(
            column(0., 2., None, false),
            [
                (2, Copy(0)),
                (1, Copy(-1)),
                (0, Copy(-1)),
                (-1, Copy(-2)),
                (-2, Copy(-2))
            ]
        );
        assert_eq!(
            column(2., 0., None, false),
            [
                (-2, Copy(-2)),
                (-1, Copy(0)),
                (0, Copy(2)),
                (1, Air),
                (2, Air)
            ]
        );
        assert_eq!(
            column(0., -2., None, false),
            [(-2, Copy(0)), (-1, Air), (0, Air)]
        );
        assert!(column(0., 2., None, true).is_empty());
        assert_eq!(column(2., 0., None, true), column(2., 0., None, false));
        assert!(column(-1., -1., None, false).is_empty());
    }

    #[test]
    fn snow_layer_fraction_and_inclusive_upward_threshold_match_worldedit() {
        assert_eq!(
            column(0., 1.4375, Some(1), false),
            [
                (1, SnowLayer(4)),
                (0, SnowBlock),
                (-1, SnowBlock),
                (-2, Copy(-2))
            ]
        );
        assert_eq!(
            column(1.25, -0.125, Some(1), false),
            [(-2, SnowBlock), (-1, SnowLayer(8)), (0, Air), (1, Air)]
        );
        assert_eq!(
            column(0., 0., Some(0), false),
            [(0, SnowLayer(1)), (-1, SnowBlock), (-2, Copy(-2))]
        );
        assert!(column(-2., 2., Some(1), false).is_empty());
    }
}
