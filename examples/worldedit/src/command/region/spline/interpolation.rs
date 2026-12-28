// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Interpolation API for fractional control points, including per-node
//! tangents. Arrays live only for the duration of a Java call.
use super::{Axis, Segment, tangents};

// Two tangent triples and 13 vectors per row. The public Node getters can
// return different positions for each coefficient, unlike command inputs.
#[fabric::java_export(class = "dev.rustfabric.worldedit.CurveMath", abi = "panama")]
fn fit(rows: &mut [f64]) -> bool {
    let (rows, tail) = rows.as_chunks_mut::<45>();
    if !tail.is_empty() {
        return false;
    }
    for row in rows {
        let copy = *row;
        let [left, right, points @ ..] = copy.as_chunks::<3>().0 else {
            return false;
        };
        let factors = tangents(*left, *right);
        for i in 0..3 {
            let term =
                |offset: usize| Axis::fit(std::array::from_fn(|j| points[offset + j][i]), factors);
            row[4 * i] = term(0).a;
            row[4 * i + 1] = term(4).b;
            row[4 * i + 2] = term(8).c + 0. * points[11][i];
            row[4 * i + 3] = points[12][i];
        }
    }
    true
}

fn coefficients(data: &[f64; 12]) -> Segment {
    Segment(std::array::from_fn(|i| Axis {
        a: data[4 * i],
        b: data[4 * i + 1],
        c: data[4 * i + 2],
        d: data[4 * i + 3],
    }))
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.CurveMath", abi = "panama")]
fn sample(row: &mut [f64], position: f64, index: i32, scale: i32, derivative: bool) -> bool {
    let j = f64::from(index);
    let t = position - j;
    let value: [f64; 3] = match &*row {
        [x, y, z, u, v, w] => {
            let combine = |a: f64, b: f64| {
                if derivative {
                    b - a
                } else {
                    a * (1. - t) + b * t
                }
            };
            [combine(*x, *u), combine(*y, *v), combine(*z, *w)]
        }
        slice => {
            let Ok(data) = slice.try_into() else {
                return false;
            };
            coefficients(data).0.map(|axis| {
                if derivative {
                    // Preserve cancellation in the global parameter used by
                    // get1stDerivative. The arc integral uses local velocity.
                    let Axis { a, b, c, .. } = axis;
                    ((a * (1.5 * position - 3. * j) + b) * (2. * position)
                        + (a * (1.5 * j) - b) * (2. * j)
                        + c)
                        * f64::from(scale)
                } else {
                    axis.position(t)
                }
            })
        }
    };
    row[..3].copy_from_slice(&value);
    true
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.CurveMath", abi = "panama")]
fn integrate(rows: &[f64], cubic: bool, start: f64, end: f64, total: f64) -> f64 {
    let mut total = total;
    let width = if cubic { 12 } else { 6 };
    let n = rows.len() / width;
    if !rows.len().is_multiple_of(width) {
        return f64::NAN;
    }
    for (i, row) in rows.chunks_exact(width).enumerate() {
        let a = if i == 0 { start } else { 0. };
        let b = if i + 1 == n { end } else { 1. };
        let length = match row {
            [x, y, z, u, v, w] => {
                let (dx, dy, dz) = (x - u, y - v, z - w);
                (dx * dx + dy * dy + dz * dz).sqrt() * (b - a)
            }
            other => {
                let Ok(data) = other.try_into() else {
                    return f64::NAN;
                };
                coefficients(data).range(a, b)
            }
        };
        total += length;
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_and_cubic_samples_preserve_endpoint_and_velocity() {
        let mut data = [0., 0., 0., 3., 4., 0.];
        assert_eq!(integrate(&data, false, 0.25, 0.75, 1.), 3.5);
        assert!(sample(&mut data, 0.25, 0, 2, false));
        assert_eq!(&data[..3], &[0.75, 1., 0.]);
        let mut row = [0.; 45];
        for group in [6, 18, 30] {
            for j in 0..4 {
                row[group + 3 * j] = j as f64;
            }
        }
        row[42] = 1.;
        assert!(fit(&mut row));
        assert_eq!(integrate(&row[..12], true, 0., 1., 0.), 0.875);
        let mut copy = row;
        assert!(sample(&mut row[..12], 1.5, 1, 3, false));
        assert_eq!(row[0], 1.5);
        assert!(sample(&mut copy[..12], 1.5, 1, 3, true));
        assert_eq!(copy[0], 3.);
    }

    #[test]
    fn malformed_rows_do_not_cross_a_slice_boundary() {
        let mut row = [8.; 44];
        assert!(!fit(&mut row));
        assert!(!sample(&mut row, 1., 1, 1, false));
        assert!(integrate(&row, false, 0., 1., 0.).is_nan());
        assert_eq!(row, [8.; 44]);
    }
}
