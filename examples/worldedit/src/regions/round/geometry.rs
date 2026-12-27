// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared geometry for command selections and mutable JVM regions. Radii in
//! calculations include half a block. Only volume takes integer user radii.

/// The JVM floors BigDecimal.valueOf on fixed double constants and half-block
/// radii, then takes the low 64 bits. For cylinders the Y argument is height.
#[fabric::java_export(class = "dev.rustfabric.worldedit.RoundGeometry", abi = "panama")]
pub(crate) fn volume(x: i32, y: i32, z: i32, cylinder: bool) -> i64 {
    let diameter = |r: i32| 2 * i128::from(r) + 1;
    let area = diameter(x) * diameter(z);
    let (cells, numerator, denominator) = if cylinder {
        // Math.PI / 4
        (
            area * i128::from(y),
            3_141_592_653_589_793_i128,
            4_000_000_000_000_000_i128,
        )
    } else {
        // ((4.0 / 3.0) * Math.PI) / 8
        (
            area * diameter(y),
            41_887_902_047_863_905_i128,
            80_000_000_000_000_000_i128,
        )
    };
    // All three diameters fit in 96 bits. Split before multiplying so even
    // the largest fractional product fits comfortably in i128.
    let whole = cells.div_euclid(denominator) * numerator;
    let fraction = cells.rem_euclid(denominator) * numerator / denominator;
    (whole + fraction) as i64
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.RoundGeometry", abi = "panama")]
pub(crate) fn sphere(x: f64, y: f64, z: f64) -> f64 {
    (x * x + y * y + z * z).sqrt().ceil()
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.RoundGeometry", abi = "panama")]
pub(crate) fn contains(x: f64, y: f64, z: f64, rx: f64, ry: f64, rz: f64) -> bool {
    let (a, b, c) = (x / rx, y / ry, z / rz);
    a * a + b * b + c * c <= 1.
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.RoundGeometry", abi = "panama")]
pub(crate) fn vertices(x: f64, z: f64) -> i32 {
    (std::f64::consts::PI * (x * x + z * z).sqrt()).ceil() as i32
}

pub(crate) fn offset(x: f64, z: f64, index: usize, count: usize) -> (i32, i32) {
    let angle = index as f64 * std::f64::consts::TAU / count as f64;
    let (sin, cos) = angle.sin_cos();
    ((cos * x).floor() as i32, (sin * z).floor() as i32)
}

/// Fill one bounded page of ordered offsets, including repeated vertices.
#[fabric::java_export(class = "dev.rustfabric.worldedit.RoundGeometry", abi = "panama")]
fn outline(x: f64, z: f64, start: i32, count: i32, page: &mut [i32]) -> i32 {
    let (pairs, tail) = page.as_chunks_mut::<2>();
    if !(0..count).contains(&start) || !tail.is_empty() || !(1..=1024).contains(&pairs.len()) {
        return -1;
    }
    let len = pairs.len().min((count - start) as usize);
    for (i, pair) in pairs[..len].iter_mut().enumerate() {
        *pair = offset(x, z, start as usize + i, count as usize).into();
    }
    len as i32
}

/// Mutable Java regions accept arbitrary varargs, signed wrapping coordinates
/// and fractional radii. Command resize has stricter storage overflow checks.
/// Frame starts with center XYZ (Y = cylinder floor), ceiling, then XYZ deltas.
/// Commit only after all parity checks; cylinder vertical changes are ordered.
#[fabric::java_export(class = "dev.rustfabric.worldedit.RoundGeometry", abi = "panama")]
fn resize(cylinder: bool, contract: bool, frame: &mut [i32], radius: &mut [f64]) -> i32 {
    let [x, y, z, ceiling, changes @ ..] = frame else {
        return -1;
    };
    let (steps, tail) = changes.as_chunks::<3>();
    if radius.len() != 3 || !tail.is_empty() {
        return -1;
    }
    let mut center = [*x, *y, *z];
    let mut top = *ceiling;
    let mut next = [0.; 3];
    for axis in 0..3 {
        if cylinder && axis == 1 {
            for &[_, dy, _] in steps {
                let height = top.wrapping_sub(center[1]);
                if contract {
                    if dy > 0 {
                        center[1] = center[1].wrapping_add(height.min(dy));
                    } else {
                        top = top.wrapping_add(height.wrapping_neg().max(dy));
                    }
                } else if dy > 0 {
                    top = top.wrapping_add(dy);
                } else {
                    center[1] = center[1].wrapping_add(dy);
                }
            }
            next[axis] = radius[axis];
            continue;
        }
        let sum = steps.iter().fold(0i32, |sum, d| sum.wrapping_add(d[axis]));
        if sum & 1 != 0 {
            return 1;
        }
        let widths = steps.iter().map(|step| step[axis].wrapping_abs());
        let delta = if cylinder {
            f64::from(widths.fold(0, i32::wrapping_add) / 2)
        } else {
            (widths.map(f64::from).sum::<f64>() / 2.).floor()
        };
        if contract {
            center[axis] = center[axis].wrapping_sub(sum / 2);
            let r = radius[axis] - delta;
            next[axis] = if r < 1.5 { 1.5 } else { r };
        } else {
            center[axis] = center[axis].wrapping_add(sum / 2);
            next[axis] = radius[axis] + delta;
        }
    }
    (*x, *y, *z, *ceiling) = (center[0], center[1], center[2], top);
    radius.copy_from_slice(&next);
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_partial_or_odd_changes_before_writing_either_buffer() {
        let original = [0, 1, 0, 2, 2, 2, -1];
        let mut coords = original;
        let mut radii = [0.5; 3];
        assert_eq!(resize(true, false, &mut coords, &mut radii), 1);
        assert_eq!(resize(true, false, &mut coords[..6], &mut radii), -1);
        assert_eq!(resize(false, true, &mut coords, &mut radii[..2]), -1);
        assert_eq!(coords, original);
        assert_eq!(radii, [0.5; 3]);
        coords[6] = -2;
        assert_eq!(resize(true, false, &mut coords, &mut radii), 0);
        assert_eq!(coords[..4], [1, 1, -1, 4]);
        assert_eq!(radii, [1.5, 0.5, 1.5]);
    }

    #[test]
    fn paged_outline_keeps_duplicates_and_preserves_unused_tail() {
        let mut data = [99; 8];
        assert_eq!(outline(0.5, 0.5, 0, 3, &mut data[..7]), -1);
        assert_eq!(outline(0.5, 0.5, 3, 3, &mut data), -1);
        assert_eq!(outline(0.5, 0.5, 0, 3, &mut data), 3);
        assert_eq!(data, [0, 0, -1, 0, -1, -1, 99, 99]);
    }
}
