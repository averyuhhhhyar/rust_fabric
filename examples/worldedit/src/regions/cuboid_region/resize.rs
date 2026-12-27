// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Session geometry and server selections choose the same endpoint but have
//! different overflow policies. Commands saturate, Java int vectors wrap.

pub(super) fn axis(first: i32, second: i32, delta: i32, contract: bool) -> bool {
    if (delta > 0) != contract {
        first >= second
    } else {
        first <= second
    }
}

/// Polygon bounds have two Y entries. Cuboid bounds contain the two XYZ
/// endpoints and report which Java references must be replaced, even for
/// zero additions. The caller clamps once after all changes succeed.
#[fabric::java_export(class = "dev.rustfabric.worldedit.RegionResize", abi = "panama")]
fn adjust(bounds: &mut [i32], x: i32, y: i32, z: i32, contract: bool) -> i32 {
    if let [min_y, max_y] = bounds {
        if x != 0 || z != 0 {
            return 0;
        }
        let target = if (y > 0) != contract { max_y } else { min_y };
        *target = target.wrapping_add(y);
        return 1;
    }

    let ([a, b], []) = bounds.as_chunks_mut::<3>() else {
        return -1;
    };
    let mut changed = 0;
    for ((left, right), delta) in a.iter_mut().zip(b).zip([x, y, z]) {
        if axis(*left, *right, delta, contract) {
            *left = left.wrapping_add(delta);
            changed |= 1;
        } else {
            *right = right.wrapping_add(delta);
            changed |= 2;
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ties_keep_the_first_endpoint_and_java_addition_wraps() {
        let mut bounds = [i32::MAX, 1, 2, 0, 1, 3];
        assert_eq!(adjust(&mut bounds, 1, 0, -4, false), 1);
        assert_eq!(bounds, [i32::MIN, 1, -2, 0, 1, 3]);
        assert_eq!(adjust(&mut bounds, -1, 0, 2, true), 3);
        assert_eq!(bounds, [i32::MIN, 1, 0, -1, 1, 3]);
    }

    #[test]
    fn polygon_crossing_is_not_normalized_until_the_last_change() {
        let mut heights = [1, 2];
        assert_eq!(adjust(&mut heights, 0, 3, 0, true), 1);
        assert_eq!(adjust(&mut heights, 1, 5, 0, false), 0);
        assert_eq!(heights, [4, 2]);
        assert_eq!(adjust(&mut heights, 0, -1, 0, true), 1);
        assert_eq!(heights, [4, 1]);
    }

    #[test]
    fn invalid_bounds_cannot_partially_write() {
        for size in [0, 1, 3, 4, 5, 7, 8, 9] {
            let mut invalid = [1; 9];
            assert_eq!(adjust(&mut invalid[..size], 1, 1, 1, false), -1);
            assert_eq!(invalid, [1; 9]);
        }
    }
}
