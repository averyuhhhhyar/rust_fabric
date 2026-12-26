// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Inclusive block geometry for a WorldEdit polygonal region.

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// Number of lattice points in the horizontal polygon times the inclusive
/// number of layers. As in WorldEdit, callers pass already-clamped world Y.
pub fn volume(points: &[(i32, i32)], min_y: i32, max_y: i32) -> Option<u64> {
    if points.len() < 3 {
        return Some(0);
    }
    let mut previous = *points.last()?;
    let mut boundary = 0_u128;
    let mut twice_area = 0_i128;
    for &(x, z) in points {
        let (px, pz) = previous;
        boundary += u128::from(gcd(x.abs_diff(px), z.abs_diff(pz)));
        twice_area += (i128::from(px) + i128::from(x)) * (i128::from(pz) - i128::from(z));
        previous = (x, z);
    }
    // Pick's theorem, counting both interior and edge points.
    let cells = (twice_area.unsigned_abs() + boundary) / 2 + 1;
    let layers = u128::from(max_y.abs_diff(min_y)) + 1;
    u64::try_from(cells.checked_mul(layers)?).ok()
}

/// Ray crossing with inclusive edges. Shared vertices toggle the result only once.
pub fn contains(points: &[(i32, i32)], x: i32, z: i32) -> bool {
    if points.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut previous = points[points.len() - 1];
    for &current in points {
        let ((left, near), (right, far)) = if previous.0 < current.0 {
            (previous, current)
        } else {
            (current, previous)
        };
        previous = current;
        if !(left..=right).contains(&x) {
            continue;
        }
        let cross = (i128::from(z) - i128::from(near)) * (i128::from(right) - i128::from(left))
            - (i128::from(far) - i128::from(near)) * (i128::from(x) - i128::from(left));
        if cross == 0 && (near.min(far)..=near.max(far)).contains(&z) {
            return true;
        }
        if cross < 0 && x != left {
            inside = !inside;
        }
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_matches_enumeration_for_inclusive_concave_shapes() {
        let mut shape = [(0, 0), (4, 0), (4, 1), (1, 1), (1, 4), (0, 4)];
        for _ in 0..2 {
            let cells = (-1..=5)
                .flat_map(|x| (-1..=5).map(move |z| (x, z)))
                .filter(|&(x, z)| contains(&shape, x, z))
                .count();
            assert_eq!(cells, 16);
            assert_eq!(volume(&shape, 3, -1), Some(80));
            shape.reverse();
        }
    }

    #[test]
    fn degeneracy_and_large_coordinates_do_not_wrap() {
        let triangle = [(0, 0), (0, 1), (1, 0)];
        assert_eq!(volume(&triangle, 0, 0), Some(3));
        assert_eq!(volume(&triangle[..2], 0, 0), Some(0));
        assert!(!contains(&triangle[..2], 0, 0));
        let (lo, hi) = (i32::MIN, i32::MAX);
        let square = [(lo, lo), (lo, hi), (hi, hi), (hi, lo)];
        assert_eq!(volume(&square, 0, 0), None);
        assert!(contains(&square, 0, 0));
    }
}
