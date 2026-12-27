// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Geometry used by EditSession when the region belongs to a JVM caller.

/// Opposite corners of WorldEdit's center cuboid. The first truncates toward
/// zero, the second rounds ties away from zero. Both saturate like Java int casts.
#[fabric::java_export(class = "dev.rustfabric.worldedit.EditGeometry", abi = "panama")]
fn center(x: f64, y: f64, z: f64, corners: &mut [i32]) -> bool {
    let [x0, y0, z0, x1, y1, z1] = corners else {
        return false;
    };
    [*x0, *y0, *z0] = [x, y, z].map(|value| value as i32);
    [*x1, *y1, *z1] = [x, y, z].map(|value| value.round() as i32);
    true
}

/// Java Math.abs keeps Integer.MIN_VALUE negative. The bounds check is
/// strict, so a stack exactly one region width away is permitted.
#[fabric::java_export(class = "dev.rustfabric.worldedit.EditGeometry", abi = "panama")]
fn intersects(x: i32, y: i32, z: i32, width: i32, height: i32, length: i32) -> bool {
    x.wrapping_abs() < width && y.wrapping_abs() < height && z.wrapping_abs() < length
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncated_and_rounded_corners_differ_on_half_blocks() {
        let mut out = [0; 6];
        assert!(center(-1.5, 0.5, -0.5, &mut out));
        assert_eq!(out, [-1, 0, 0, -2, 1, -1]);
        assert!(center(f64::NAN, f64::INFINITY, f64::NEG_INFINITY, &mut out));
        assert_eq!(out, [0, i32::MAX, i32::MIN, 0, i32::MAX, i32::MIN]);
        assert!(!center(0., 0., 0., &mut out[1..]));
        assert_eq!(out[1], i32::MAX);
    }

    #[test]
    fn disjoint_on_any_axis_permits_stacking() {
        assert!(intersects(-1, 0, 3, 2, 1, 4));
        assert!(intersects(i32::MIN, 0, 0, 2, 1, 4));
        assert!(!intersects(-2, 0, 3, 2, 1, 4));
        assert!(!intersects(0, 1, 0, 2, 1, 4));
        assert!(!intersects(0, 0, 4, 2, 1, 4));
    }
}
