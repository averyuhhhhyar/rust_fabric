// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Sampling for plugin-owned patterns. No JVM block, handle or reference
//! escapes a call. Only primitive thresholds and coordinates cross the ABI.

/// Java's floorMod has the sign of the divisor, including a size that has
/// overflowed to a negative int. Command clipboards always have positive sizes.
pub(super) fn phase(position: i32, offset: i32, size: i32) -> i32 {
    let rem = position.wrapping_add(offset).wrapping_rem(size);
    if rem != 0 && (rem ^ size) < 0 {
        rem + size
    } else {
        rem
    }
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.PatternSampling", abi = "panama")]
fn wrap(point: &mut [i32], size: &[i32], origin: &[i32], offset: &[i32]) -> bool {
    if [point.len(), size.len(), origin.len(), offset.len()] != [3; 4] || size.contains(&0) {
        return false;
    }
    for i in 0..3 {
        point[i] = phase(point[i], offset[i], size[i]).wrapping_add(origin[i]);
    }
    true
}

/// Build cumulative upper bounds on first use after each addition. The public
/// method can receive negative weights and non-finite doubles from plugins.
/// Only ordered cutoffs allow binary search.
#[fabric::java_export(class = "dev.rustfabric.worldedit.PatternSampling", abi = "panama")]
fn bins(weights: &mut [f64]) -> bool {
    let mut total = 0.;
    for n in weights.iter_mut() {
        total += *n;
        *n = total;
    }
    let mut sorted = true;
    let mut previous = f64::NEG_INFINITY;
    for n in weights {
        *n /= total;
        sorted &= *n >= previous;
        previous = *n;
    }
    sorted
}

pub(super) fn selected<T>(buckets: &[T], unit: f64, cutoff: impl Fn(&T) -> f64) -> Option<usize> {
    let ix = buckets.partition_point(|entry| cutoff(entry) < unit);
    (unit <= cutoff(buckets.get(ix)?)).then_some(ix)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.PatternSampling", abi = "panama")]
fn pick(buckets: &[f64], sorted: bool, unit: f64) -> i32 {
    let choice = if sorted {
        selected(buckets, unit, |x| *x)
    } else {
        buckets.iter().position(|&upper| unit <= upper)
    };
    choice.and_then(|n| i32::try_from(n).ok()).unwrap_or(-1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_weights_include_exact_zero_and_follow_insertion_order() {
        let mut bins1 = [0., 1., 1.];
        assert!(bins(&mut bins1));
        for (u, index) in [(0., 0), (0.5, 1), (0.5_f64.next_up(), 2)] {
            assert_eq!(pick(&bins1, true, u), index);
        }
        for mut values in [
            [0.; 3],
            [1., -1., 1.],
            [1., f64::INFINITY, 1.],
            [1., f64::NAN, 2.],
        ] {
            let original = values;
            assert!(!bins(&mut values));
            let total = original.into_iter().fold(0., |sum, n| sum + n);
            for unit in [0., 0.1, 0.5, 0.999] {
                let mut prefix = 0.;
                let result = original.iter().position(|x| {
                    prefix += x;
                    unit <= prefix / total
                });
                assert_eq!(pick(&values, false, unit), result.map_or(-1, |i| i as i32));
            }
        }
        assert_eq!(pick(&[], true, 0.2), -1);
    }

    #[test]
    fn full_extent_repeats_wrap_before_modulo_and_before_origin_addition() {
        let mut point = [i32::MAX, -3, 17];
        assert!(wrap(&mut point, &[3, 2, 4], &[1, i32::MAX, -1], &[1, 0, 1]));
        assert_eq!(point, [2, i32::MIN, 1]);
        assert_eq!(phase(i32::MIN, 0, -1), 0);
        assert_eq!(phase(1, 0, -3), -2);
        let old = point;
        assert!(!wrap(&mut point, &[1, 2, 0], &[0; 3], &[0; 3]));
        assert_eq!(point, old);
        assert!(!wrap(&mut point, &[], &[], &[]));
    }
}
