// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::internal::util::region_optimized_vector_sorter::sort_by_position;
use crate::math::BlockVector3;

/// Each axis fits a JVM segment length even when three times the point count
/// would overflow an int. Keep the original objects and all list access in Java.
#[fabric::java_export(
    class = "dev.rustfabric.worldedit.VectorSort",
    abi = "panama",
    segments = "sortSegments"
)]
fn sort(x: &[i32], y: &[i32], z: &[i32], order: &mut [i32]) -> bool {
    let Ok(size) = i32::try_from(order.len()) else {
        return false;
    };
    if x.len() != order.len() || y.len() != order.len() || z.len() != order.len() {
        return false;
    }
    for (slot, index) in order.iter_mut().zip(0..size) {
        *slot = index;
    }
    sort_by_position(order, |index| {
        let i = index as usize;
        BlockVector3::new(x[i], y[i], z[i])
    });
    true
}

#[cfg(test)]
mod tests {
    use super::sort;

    #[test]
    fn invalid_axes_leave_output_untouched() {
        let mut order = [-1; 2];
        let xy = &[0, 1];
        assert!(!sort(&[], xy, xy, &mut order));
        assert!(!sort(xy, &[2], xy, &mut order));
        assert!(!sort(xy, xy, &[0, 1, 2], &mut order));
        assert!(!sort(&[], &[], &[], &mut order));
        assert_eq!(order, [-1; 2]);
        assert!(sort(&[], &[], &[], &mut []));
    }

    #[test]
    fn permutation_preserves_tied_positions() {
        let mut order = [-1; 5];
        assert!(sort(
            &[1, -1, 0, 5, 0],
            &[9, 0, 10, 9, 8],
            &[2, 0, 14, 15, 0],
            &mut order,
        ));
        assert_eq!(order, [1, 2, 0, 3, 4]);
    }
}
