// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Keep custom BlockState objects and their equality/material callbacks in
//! Java. The native buffer holds indices into the original JVM array, never
//! addresses. Read batches contain only cells of the same simultaneous pass.
use super::{Morph, adjacent, winner};
use fabric::java::{JIntArray, JObject, Java};

const BATCH: usize = 256;
type Row = [i32; 7];
type Visits<'a> = dyn FnMut(&mut [Row], bool) -> fabric::Result<bool> + 'a;

#[fabric::java_export(class = "dev.rustfabric.worldedit.MorphPlan", abi = "panama")]
fn width(radius: f64, erode: i32, dilate: i32) -> i32 {
    let bound = i64::from(radius.ceil() as i32) * 2 + 3;
    if bound < 0 {
        return -1;
    }
    let Some(volume) = bound.checked_pow(3) else {
        return 0;
    };
    let passes = i64::from(erode.max(0)) + i64::from(dilate.max(0));
    if volume > 1 << 20 || passes > 65_536 || passes > (64 << 20) / volume {
        return 0;
    }
    bound as i32
}

fn evolve(
    morph: Morph,
    side: usize,
    radius: f64,
    read: &mut Visits<'_>,
) -> fabric::Result<Option<Vec<i32>>> {
    let volume = side.pow(3);
    let mut current: Vec<i32> = (0..volume as i32).collect();
    let mut next = current.clone();
    let mut indices = Vec::new();
    let square = |i: usize| (i.abs_diff(side / 2) as f64).powi(2);
    // EditSession observes X/Y/Z order. Use the same internal Y/Z/X
    // layout as command morph so face order cannot diverge.
    for x in 1..side - 1 {
        for y in 1..side - 1 {
            for z in 1..side - 1 {
                if square(x) + square(y) + square(z) > radius * radius {
                    continue;
                }
                indices.push((y * side + z) * side + x);
            }
        }
    }
    let mut frame = [[0; 7]; BATCH];
    for (erosion, (minimum, iterations)) in [(true, morph.erode), (false, morph.dilate)] {
        for _ in 0..iterations {
            for batch in indices.chunks(BATCH) {
                let rows = &mut frame[..batch.len()];
                for (row, &i) in rows.iter_mut().zip(batch) {
                    row[0] = current[i];
                    row[1..].copy_from_slice(&adjacent(&current, side, i));
                }
                if !read(rows, erosion)? {
                    return Ok(None);
                }
                for (&i, &[_, votes @ ..]) in batch.iter().zip(rows.iter()) {
                    next[i] = winner(current[i], adjacent(&current, side, i), minimum, votes);
                }
            }
            // Unlike built-in command materials, a plugin may return
            // different answers each time. Do not stop at a fixed point.
            std::mem::swap(&mut current, &mut next);
        }
    }
    Ok(Some(current))
}

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.MorphBlocks",
    name = "sample",
    descriptor = "(Ljava/lang/Object;[II)Z"
)]
fn sample(
    java: &mut Java,
    cursor: &JObject<'_>,
    frame: &JObject<'_>,
    count: i32,
) -> fabric::Result<bool> {
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.MorphPlan")]
fn traverse<'a>(
    java: &mut Java<'_, 'a>,
    cursor: JObject<'a>,
    frame: JObject<'a>,
    result: JObject<'a>,
    radius: f64,
) -> fabric::Result<bool> {
    let frame = java.env.cast_local::<JIntArray>(frame)?;
    let result = java.env.cast_local::<JIntArray>(result)?;
    if frame.len(java.env)? != BATCH * 7 {
        return Ok(false);
    }
    let mut header = [0; 4];
    frame.get_region(java.env, 0, &mut header)?;
    let [e, ne, d, nd] = header;
    let side = width(radius, ne, nd);
    if side <= 0 || result.len(java.env)? != (side as usize).pow(3) {
        return Ok(false);
    }
    let morph = Morph {
        erode: (e, ne),
        dilate: (d, nd),
    };
    let Some(indices) = evolve(morph, side as usize, radius, &mut |rows, erosion| {
        frame.set_region(java.env, 0, rows.as_flattened())?;
        let n = rows.len() as i32;
        if !sample(java, &cursor, &frame, if erosion { n } else { -n })? {
            return Ok(false);
        }
        frame.get_region(java.env, 0, rows.as_flattened_mut())?;
        Ok(true)
    })?
    else {
        return Ok(false);
    };
    result.set_region(java.env, 0, &indices)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn before_reads_reject_excessive_volume_or_iterations() {
        assert_eq!(width(0., 0, 0), 3);
        assert_eq!(width(2.01, 0, 0), 9);
        assert_eq!(width(-1., 1, 1), 1);
        assert_eq!(width(-2., 1, 1), -1);
        for args in [
            (f64::INFINITY, 1, 0),
            (50., 1, 0),
            (49., 100, 0),
            (1., i32::MAX, i32::MAX),
        ] {
            assert_eq!(width(args.0, args.1, args.2), 0);
        }
    }

    #[test]
    fn batches_retain_winning_slots_and_requery_stable_rows() {
        let mut reads = Vec::new();
        let morph = Morph {
            erode: (2, 2),
            dilate: (6, 1),
        };
        let result = evolve(morph, 3, 0., &mut |rows, erode| {
            reads.push((rows[0][0], erode));
            assert_eq!(rows[0][1..], [10, 14, 16, 12, 22, 4]);
            rows[0][1..].copy_from_slice(&[1, 1, 2, 2, 0, 0]);
            Ok(true)
        })
        .unwrap()
        .unwrap();
        assert_eq!(result[13], 16);
        assert_eq!(reads, [(13, true), (16, true), (16, false)]);
        assert!(
            evolve(morph, 5, 1., &mut |_, _| Ok(false))
                .unwrap()
                .is_none()
        );
    }
}
