// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! WorldEdit's JVM affine record uses three rows of four doubles. Keep
//! translation separate so clipboard transformations still cost three rows
//! of three. A Java call lends its own coefficient copy for the result.

use crate::math::transform::{Transform, sin_cos};

#[derive(Clone, Copy)]
pub(super) struct Affine {
    linear: Transform,
    offset: [f64; 3],
}

impl Affine {
    pub(super) fn read(input: &[f64]) -> Option<Self> {
        let &[a, b, c, d, e, f, g, h, i, j, k, l] = input else {
            return None;
        };
        Some(Self {
            linear: Transform([[a, b, c], [e, f, g], [i, j, k]]),
            offset: [d, h, l],
        })
    }

    fn write(self, rows: &mut [f64]) {
        for ((row, axes), offset) in rows
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(self.linear.0)
            .zip(self.offset)
        {
            row[..3].copy_from_slice(&axes);
            row[3] = offset;
        }
    }

    pub(super) fn apply(self, point: [f64; 3]) -> [f64; 3] {
        let aligned = self.linear.vector(point);
        std::array::from_fn(|i| aligned[i] + self.offset[i])
    }

    pub(super) fn flags(self) -> i32 {
        i32::from(self.linear == Transform::default() && self.offset == [0.; 3])
            | (i32::from(self.linear.horizontal_flip()) << 1)
            | (i32::from(self.linear.vertical_flip()) << 2)
    }

    fn compose(self, other: Self) -> Self {
        Self {
            linear: self.linear.combine(other.linear),
            offset: self.apply(other.offset),
        }
    }

    // Preserve the operation order of WorldEdit's cofactor expansion.
    // Singular inputs deliberately produce IEEE infinities and NaNs.
    fn inverse(self) -> Self {
        let [[a, b, c], [e, f, g], [i, j, k]] = self.linear.0;
        let [d, h, l] = self.offset;
        let det = a * (f * k - g * j) - b * (e * k - i * g) + c * (e * j - i * f);
        Self {
            linear: Transform([
                [
                    (f * k - j * g) / det,
                    (j * c - b * k) / det,
                    (b * g - f * c) / det,
                ],
                [
                    (i * g - e * k) / det,
                    (a * k - i * c) / det,
                    (e * c - a * g) / det,
                ],
                [
                    (e * j - i * f) / det,
                    (i * b - a * j) / det,
                    (a * f - e * b) / det,
                ],
            ]),
            offset: [
                (b * (k * h - g * l) + c * (f * l - j * h) - d * (f * k - j * g)) / det,
                (a * (g * l - k * h) - c * (e * l - i * h) + d * (e * k - i * g)) / det,
                (a * (j * h - f * l) + b * (e * l - i * h) - d * (e * j - i * f)) / det,
            ],
        }
    }
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.AffineValues", abi = "panama")]
fn compose(rows: &mut [f64], other: &[f64]) -> bool {
    let (Some(a), Some(b)) = (Affine::read(rows), Affine::read(other)) else {
        return false;
    };
    a.compose(b).write(rows);
    true
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.AffineValues", abi = "panama")]
fn invert(rows: &mut [f64]) -> bool {
    let Some(a) = Affine::read(rows) else {
        return false;
    };
    a.inverse().write(rows);
    true
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.AffineValues", abi = "panama")]
fn apply(rows: &[f64], point: &mut [f64]) -> bool {
    let (Some(a), [x, y, z]) = (Affine::read(rows), point) else {
        return false;
    };
    [*x, *y, *z] = a.apply([*x, *y, *z]);
    true
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.AffineValues", abi = "panama")]
fn rotate(rows: &mut [f64], axis: i32, degrees: f64, sine: f64, cosine: f64) -> bool {
    let Some(a) = Affine::read(rows) else {
        return false;
    };
    let (s, c) = exact_turn(degrees, sine, cosine);
    let linear = Transform(match axis {
        0 => [[1., 0., 0.], [0., c, -s], [0., s, c]],
        1 => [[c, 0., s], [0., 1., 0.], [-s, 0., c]],
        2 => [[c, -s, 0.], [s, c, 0.], [0., 0., 1.]],
        _ => return false,
    });
    a.compose(Affine {
        linear,
        offset: [0.; 3],
    })
    .write(rows);
    true
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.AffineValues", abi = "panama")]
fn flags(rows: &[f64]) -> i32 {
    let Some(a) = Affine::read(rows) else {
        return -1;
    };
    a.flags()
}

fn exact_turn(degrees: f64, sine: f64, cosine: f64) -> (f64, f64) {
    // MathUtils special-cases only exact signed-int quarter turns. For
    // other angles use the running JDK's Math.sin / Math.cos results.
    let whole = degrees as i32;
    if degrees == f64::from(whole) && whole % 90 == 0 {
        sin_cos(degrees)
    } else {
        (sine, cosine)
    }
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.ScalarMath", abi = "panama")]
fn angle(degrees: f64, computed: f64, cosine: bool) -> f64 {
    let (sin, cos) = exact_turn(degrees, computed, computed);
    if cosine { cos } else { sin }
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.ScalarMath", abi = "panama")]
fn divisor_mod(a: i32, n: i32) -> i32 {
    // Java promotes this expression to double, then casts NaN to zero
    // for a zero divisor. MIN / -1 must not overflow.
    let (a, n) = (f64::from(a), f64::from(n));
    (a - n * (a / n).floor()) as i32
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.ScalarMath", abi = "panama")]
fn round_half_up(value: f64) -> f64 {
    // Math.round saturates at Long.MAX_VALUE. Preserve sign for -0
    // and negative fractions whose absolute value rounds to zero.
    if value.is_nan() {
        return value;
    }
    value.round().abs().min(i64::MAX as f64).copysign(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: [f64; 12] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.];

    #[test]
    fn scalar_api_respects_jvm_conversions() {
        assert_eq!(angle(-270., 0., false), 1.);
        assert_eq!(angle(90., 0.125, true), 0.);
        assert_eq!(angle(3_600_000_000., 0.25, true), 0.25);
        assert_eq!(divisor_mod(i32::MIN, -1), 0);
        assert_eq!(divisor_mod(14, -5), -1);
        assert_eq!(divisor_mod(-14, 5), 1);
        assert_eq!(divisor_mod(-14, 0), 0);
        assert_eq!(round_half_up(-0.25).to_bits(), (-0.0_f64).to_bits());
        assert_eq!(round_half_up(-0.5), -1.);
        assert_eq!(round_half_up(f64::INFINITY), i64::MAX as f64);
        assert!(round_half_up(f64::NAN).is_nan());
    }

    #[test]
    fn invalid_shapes_do_not_modify_the_caller() {
        let mut m = ID;
        assert!(!compose(&mut m, &ID[..11]));
        assert!(!rotate(&mut m, 3, 90., 1., 0.));
        assert!(!invert(&mut m[..9]));
        assert!(!apply(&ID, &mut m));
        assert_eq!(flags(&m[..8]), -1);
        assert_eq!(m, ID);
    }

    #[test]
    fn half_and_quarter_turns_with_an_offset_are_reversible() {
        let mut m = ID;
        m[3] = 10.;
        assert!(rotate(&mut m, 1, -90., -1., 1e-15));
        assert!(rotate(&mut m, 0, 180., 1e-15, -1.));
        assert_eq!(flags(&m), 6);
        let mut point = [2., 3., 4.];
        assert!(apply(&m, &mut point));
        assert_eq!(point, [14., -3., 2.]);
        let old = m;
        assert!(invert(&mut m));
        assert!(apply(&m, &mut point));
        assert_eq!(point, [2., 3., 4.]);
        assert!(compose(&mut m, &old));
        assert_eq!(flags(&m), 1);
    }
}
