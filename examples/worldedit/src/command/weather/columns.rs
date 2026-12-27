// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Weather scans expose positions only. Extent callbacks can change the
//! next material or refuse a write, so no JVM state is prefetched.

pub(super) fn inside(dx: i32, dz: i32, radius: f64) -> bool {
    // BlockVector3.distanceSq evaluates in Java int arithmetic. In particular
    // the pinned exclusion predicate is false for a NaN radius.
    let distance = dx.wrapping_mul(dx).wrapping_add(dz.wrapping_mul(dz));
    radius.is_nan() || f64::from(distance) <= radius * radius
}

/// The world bounds are read twice by the public API. Preserve those reads
/// and progress through the X-major square, at most one page per call.
#[fabric::java_export(class = "dev.rustfabric.worldedit.WeatherColumns", abi = "panama")]
fn page(data: &mut [i32], x: i32, y: i32, z: i32, radius: f64, height: i32) -> i32 {
    let [min, max, floor, ceiling, cursor, low, high, data @ ..] = data else {
        return -1;
    };
    let (cells, tail) = data.as_chunks_mut::<2>();
    if cells.is_empty() || !tail.is_empty() || *cursor < 0 {
        return -1;
    }
    let center = (*min).max((*max).min(y));
    *low = (*floor).max(center.wrapping_sub(height));
    *high = (*ceiling).min(center.wrapping_add(height));
    let reach = radius.ceil() as i32;
    if reach < 0 || low >= high {
        *cursor = -1;
        return 0;
    }
    // Refuse an unrepresentable cursor or a wrapping Java for-loop before
    // yielding any positions, rather than editing a prefix of such a scan.
    let Some(width) = reach.checked_mul(2).and_then(|n| n.checked_add(1)) else {
        return -1;
    };
    let Some(total) = width.checked_mul(width) else {
        return -1;
    };
    if *cursor >= total
        || [x, z]
            .into_iter()
            .any(|v| v.checked_sub(reach).is_none() || v >= i32::MAX - reach)
    {
        return -1;
    }
    let mut count = 0;
    for _ in 0..cells.len() {
        let dx = *cursor / width - reach;
        let dz = *cursor % width - reach;
        if inside(dx, dz, radius) {
            cells[count] = [x + dx, z + dz];
            count += 1;
        }
        *cursor += 1;
        if *cursor == total {
            *cursor = -1;
            break;
        }
    }
    count as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_equal_command_order_even_when_a_page_has_no_hits() {
        let mut data = [-64, 319, -64, 319, 0, 0, 0, 0, 0];
        let mut ordered = Vec::new();
        while data[4] >= 0 {
            let count = page(&mut data, -4, -100, 8, 1., 3);
            assert_eq!(&data[5..7], &[-64, -61]);
            match count {
                0 => (),
                1 => ordered.push((data[7], data[8])),
                _ => panic!("invalid single-cell page"),
            }
        }
        assert_eq!(ordered, [(-5, 8), (-4, 7), (-4, 8), (-4, 9), (-3, 8)]);
        assert_eq!(page(&mut data, 0, 0, 0, 1., 4), -1);
    }

    #[test]
    fn bounds_and_invalid_inputs() {
        for (x, radius, count) in [
            (0, -1., 0),
            (0, f64::NAN, 1),
            (0, 0., 1),
            (0, 1.5, 9),
            (0, f64::INFINITY, -1),
            (i32::MIN, 1., -1),
            (i32::MAX, 0., -1),
        ] {
            let mut data = [0; 57];
            data[..4].copy_from_slice(&[-64, 319, -60, 300]);
            assert_eq!(page(&mut data, x, -100, 2, radius, 8), count);
            assert_eq!(&data[5..7], &[-60, -56]);
        }
        let mut data = [0; 8];
        assert_eq!(page(&mut data, 0, 0, 0, 0., 8), -1);
    }
}
