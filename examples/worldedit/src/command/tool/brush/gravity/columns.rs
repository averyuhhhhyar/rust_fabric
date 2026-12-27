// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Each callback column is read completely before its first write. A write
//! can affect the next column, so a single column is the batching boundary.
use crate::regions::MAX_REGION_CELLS;

const MAX_COLUMN: usize = 65_536;

pub(super) fn moves<E>(
    occupied: impl ExactSizeIterator<Item = usize> + Clone,
    mut emit: impl FnMut(usize, Option<usize>) -> Result<(), E>,
) -> Result<(), E> {
    for (dest, source) in occupied.clone().enumerate() {
        if dest != source {
            emit(dest, Some(source))?;
        }
    }
    let height = occupied.len();
    for source in occupied {
        if source >= height {
            emit(source, None)?;
        }
    }
    Ok(())
}

// Count the actual floating-point steps, including a clipped fractional
// lower bound. Reject a wrapped or oversized scan before the first read.
fn steps(mut lo: f64, hi: f64) -> Option<u64> {
    if lo < f64::from(i32::MIN) || hi >= f64::from(i32::MAX) + 1. {
        return None;
    }
    let mut count = 0;
    while lo <= hi {
        if count == MAX_COLUMN as u64 {
            return None;
        }
        count += 1;
        lo += 1.;
    }
    Some(count)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.GravityColumns", abi = "panama")]
fn height(x: i32, z: i32, radius: f64, low: f64, high: f64) -> i32 {
    if radius.is_nan() || radius < 0. || low.is_nan() || high.is_nan() || low > high {
        return 0;
    }
    let span = |v| steps(f64::from(v) - radius, f64::from(v) + radius);
    match (span(x), span(z), steps(low, high)) {
        (Some(w), Some(d), Some(h)) if w * d * h <= MAX_REGION_CELLS => h as i32,
        _ => -1,
    }
}

// Input contains the non-air offsets. Each output row is a destination
// and either a full block's source index or -1 for an air write.
#[fabric::java_export(class = "dev.rustfabric.worldedit.GravityColumns", abi = "panama")]
fn compact(occupied: &[i32], count: i32, output: &mut [i32]) -> i32 {
    if occupied.len() > MAX_COLUMN || output.len() != occupied.len() * 2 {
        return -1;
    }
    let Some(rows) = occupied.get(..count as usize) else {
        return -1;
    };
    if rows.iter().any(|&v| v as usize >= occupied.len()) || !rows.windows(2).all(|p| p[0] < p[1]) {
        return -1;
    }
    // Destinations are below rows.len() and clears at or above it. Each
    // index occurs at most once, so the output always fits one column.
    let mut writes = 0;
    let result = moves(rows.iter().map(|&v| v as usize), |dest, source| {
        output[2 * writes] = dest as i32;
        output[2 * writes + 1] = source.map_or(-1, |v| v as i32);
        writes += 1;
        Ok::<_, std::convert::Infallible>(())
    });
    let Ok(()) = result;
    writes as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_before_callbacks() {
        assert_eq!(height(0, 0, 1.25, -1.25, 1.25), 3);
        assert_eq!(height(-1, 0, 1.5, -1., 1.5), 3);
        assert_eq!(height(0, 0, 0., 1., 0.), 0);
        assert_eq!(height(0, 0, f64::NAN, 0., 0.), 0);
        assert_eq!(height(0, 0, f64::INFINITY, 0., 0.), -1);
        assert_eq!(height(i32::MAX, 0, 1., 0., 0.), -1);
        assert_eq!(height(0, 0, 2048., 0., 0.), -1);
        assert_eq!(height(0, 0, 0., 0., MAX_COLUMN as f64), -1);
    }

    #[test]
    fn compaction_is_stable_for_every_eight_block_column() {
        for bits in 0..=u8::MAX {
            let mut input = [0; 8];
            let mut cells = [None; 8];
            let mut count = 0;
            for (i, cell) in cells.iter_mut().enumerate() {
                if bits & (1 << i) != 0 {
                    input[count] = i as i32;
                    *cell = Some(i as i32);
                    count += 1;
                }
            }
            let mut output = [0; 16];
            let n = compact(&input, count as i32, &mut output);
            assert!((0..=8).contains(&n));
            let mut previous = -1;
            for row in output[..2 * n as usize].as_chunks::<2>().0 {
                assert!(row[0] > previous);
                previous = row[0];
                cells[row[0] as usize] = (row[1] >= 0).then_some(row[1]);
            }
            assert!(
                cells[..count]
                    .iter()
                    .copied()
                    .eq(input[..count].iter().copied().map(Some))
            );
            assert!(cells[count..].iter().all(Option::is_none));
        }
    }

    #[test]
    fn malformed_columns_leave_outputs_untouched() {
        let mut out = [77; 4];
        for (input, n) in [
            ([1, 1], 2),
            ([1, 0], 2),
            ([-1, 0], 1),
            ([2, 0], 1),
            ([0, 1], -1),
            ([0, 1], 3),
        ] {
            assert_eq!(compact(&input, n, &mut out), -1);
        }
        assert_eq!(compact(&[1, 0], 1, &mut out[..3]), -1);
        assert_eq!(out, [77; 4]);
    }
}
