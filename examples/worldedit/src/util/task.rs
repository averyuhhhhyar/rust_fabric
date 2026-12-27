// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Progress for JVM future and iterator views. All callbacks stay on
//! their owning thread. Splitting does one bulk transfer per group.

#[fabric::java_export(class = "dev.rustfabric.worldedit.TaskProgress", abi = "panama")]
fn fraction(visited: i32, size: i32) -> f64 {
    if size <= 0 {
        1.
    } else {
        (f64::from(visited) / f64::from(size)).clamp(0., 1.)
    }
}

/// Both split methods in WorldEdit 7.4.7-beta-01 leave the divisor at zero.
/// Determinate values are already clamped to [0, 1]. A positive sum thus
/// saturates to one, while zero or a NaN sample produces NaN.
#[fabric::java_export(class = "dev.rustfabric.worldedit.TaskProgress", abi = "panama")]
fn combine(samples: &[f64]) -> f64 {
    if samples.iter().sum::<f64>() > 0. {
        1.
    } else {
        f64::NAN
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completion_and_progress_saturate() {
        assert_eq!(fraction(0, 0), 1.);
        assert_eq!(fraction(5, -1), 1.);
        assert_eq!(fraction(3, 4), 0.75);
        assert_eq!(fraction(i32::MIN, 4), 0.);
        assert_eq!(fraction(i32::MAX, 4), 1.);
    }

    #[test]
    fn split_preserves_the_pinned_zero_divisor() {
        assert!(combine(&[]).is_nan());
        assert!(combine(&[0., -0.]).is_nan());
        assert!(combine(&[0.5, f64::NAN]).is_nan());
        assert_eq!(combine(&[0., f64::MIN_POSITIVE]), 1.);
        assert_eq!(combine(&[0., 0.1, 0.5]), 1.);
    }
}
