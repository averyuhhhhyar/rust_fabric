// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! One traversal for server edits and public EditSession callers. JVM callers
//! resume at the first *unwritten* symmetry group. A point on an axis still
//! triggers every callback in order, even when two positions coincide.

use std::mem::take;

type Point = [i32; 3];

pub(super) enum Shape {
    Sphere([f64; 3]),
    Cylinder([f64; 2], i32),
    Cone([f64; 2], i32, f64),
    Pyramid(i32),
}

impl Shape {
    pub(super) fn place<E>(
        &self,
        hollow: bool,
        mut apply: impl FnMut(Point) -> Result<(), E>,
    ) -> Result<(), E> {
        self.groups([0; 3], hollow, &mut |points| {
            points.iter().copied().try_for_each(&mut apply)
        })
    }

    fn groups<E>(
        &self,
        start: Point,
        hollow: bool,
        send: &mut impl FnMut(&[Point]) -> Result<(), E>,
    ) -> Result<(), E> {
        match *self {
            Self::Sphere(r) => sphere(start, r, hollow, send),
            Self::Cylinder(r, h) => cylinder(start, r, h, hollow, send),
            Self::Cone(r, h, t) => cone(start, r, h, hollow.then_some(t), send),
            Self::Pyramid(h) => pyramid(start, h, hollow, send),
        }
    }
}

// The first coordinate in each loop is exactly zero, even for a zero
// effective radius whose reciprocal is infinite.
fn normalized(value: i32, inverse: f64) -> f64 {
    if value == 0 {
        0.0
    } else {
        f64::from(value) * inverse
    }
}

fn sphere<E>(
    [x0, mut y0, mut z0]: Point,
    radius: [f64; 3],
    hollow: bool,
    send: &mut impl FnMut(&[Point]) -> Result<(), E>,
) -> Result<(), E> {
    let [rx, ry, rz] = radius.map(|r| r + 0.5);
    let (ix, iy, iz) = (1. / rx, 1. / ry, 1. / rz);
    let squared = |v: f64| v * v;
    for x in x0..=rx.ceil() as i32 {
        let xx = squared(normalized(x, ix));
        let xx1 = squared(f64::from(x.wrapping_add(1)) * ix);
        if xx > 1. {
            break;
        }
        for y in take(&mut y0)..=ry.ceil() as i32 {
            let yy = squared(normalized(y, iy));
            let yy1 = squared(f64::from(y.wrapping_add(1)) * iy);
            if xx + yy > 1. {
                break;
            }
            for z in take(&mut z0)..=rz.ceil() as i32 {
                let zz = squared(normalized(z, iz));
                if xx + yy + zz > 1. {
                    break;
                }
                if hollow
                    && xx1 + yy + zz <= 1.
                    && xx + yy1 + zz <= 1.
                    && xx + yy + squared(f64::from(z.wrapping_add(1)) * iz) <= 1.
                {
                    continue;
                }
                send(&[
                    [x, y, z],
                    [-x, y, z],
                    [x, -y, z],
                    [x, y, -z],
                    [-x, -y, z],
                    [x, -y, -z],
                    [-x, y, -z],
                    [-x, -y, -z],
                ])?;
            }
        }
    }
    Ok(())
}

fn cylinder<E>(
    [x0, mut y0, mut z0]: Point,
    radius: [f64; 2],
    height: i32,
    hollow: bool,
    send: &mut impl FnMut(&[Point]) -> Result<(), E>,
) -> Result<(), E> {
    if height <= 0 {
        return Ok(());
    }
    let [rx, rz] = radius.map(|r| r + 0.5);
    let (ix, iz) = (1. / rx, 1. / rz);
    let squared = |v: f64| v * v;
    for x in x0..=rx.ceil() as i32 {
        let xx = squared(normalized(x, ix));
        if xx > 1. {
            break;
        }
        for z in take(&mut z0)..=rz.ceil() as i32 {
            let zz = squared(normalized(z, iz));
            if xx + zz > 1. {
                break;
            }
            if hollow
                && squared(f64::from(x.wrapping_add(1)) * ix) + zz <= 1.
                && xx + squared(f64::from(z.wrapping_add(1)) * iz) <= 1.
            {
                continue;
            }
            for y in take(&mut y0)..height {
                quadrants(x, y, z, send)?;
            }
        }
    }
    Ok(())
}

fn cone<E>(
    [mut x0, y0, mut z0]: Point,
    [rx, rz]: [f64; 2],
    height: i32,
    thickness: Option<f64>,
    send: &mut impl FnMut(&[Point]) -> Result<(), E>,
) -> Result<(), E> {
    if rx * rx == 0.0 || rz * rz == 0.0 || rx.is_nan() || rz.is_nan() {
        return Ok(());
    }
    let layers = height.wrapping_abs();
    let height2 = f64::from(height).powi(2);
    let x2 = rx * rx;
    let z2 = rz * rz;
    for y in y0..layers {
        let taper = f64::from(y - layers).powi(2) / height2;
        for x in take(&mut x0)..=rx.ceil() as i32 {
            let xx = f64::from(x).powi(2) / x2;
            // Once a nonnegative coordinate passes the surface, no larger
            // coordinate on the same axis can be inside it.
            if xx > taper {
                break;
            }
            for z in take(&mut z0)..=rz.ceil() as i32 {
                let zz = f64::from(z).powi(2) / z2;
                if xx + zz > taper {
                    break;
                }
                if let Some(t) = thickness {
                    let next_layer = f64::from(y) + t;
                    let x_inside = (f64::from(x) + t).powi(2) / x2 + zz <= taper;
                    let z_inside = xx + (f64::from(z) + t).powi(2) / z2 <= taper;
                    let y_inside = xx + zz <= (next_layer - f64::from(layers)).powi(2) / height2;
                    if x_inside && z_inside && y_inside && next_layer != f64::from(layers) {
                        continue;
                    }
                }
                quadrants(x, if height < 0 { -y } else { y }, z, send)?;
            }
        }
    }
    Ok(())
}

fn pyramid<E>(
    [mut x0, y0, mut z0]: Point,
    height: i32,
    hollow: bool,
    send: &mut impl FnMut(&[Point]) -> Result<(), E>,
) -> Result<(), E> {
    for y in y0..height {
        let size = height - 1 - y;
        for x in take(&mut x0)..=size {
            for z in take(&mut z0)..=size {
                if !hollow || z == size || x == size {
                    quadrants(x, y, z, send)?;
                }
            }
        }
    }
    Ok(())
}

fn quadrants<E>(
    x: i32,
    y: i32,
    z: i32,
    send: &mut impl FnMut(&[Point]) -> Result<(), E>,
) -> Result<(), E> {
    send(&[[x, y, z], [-x, y, z], [x, y, -z], [-x, y, -z]])
}

/// XYZ resume header followed by signed XYZ offsets. A negative first word
/// signals exhaustion. The return value counts valid payload words only.
#[fabric::java_export(class = "dev.rustfabric.worldedit.ShapePages", abi = "panama")]
fn page(data: &mut [i32], kind: i32, x: f64, y: f64, z: f64, height: i32, filled: bool) -> i32 {
    let shape = match kind {
        0 => Shape::Sphere([x, y, z]),
        1 => Shape::Cylinder([x, z], height),
        2 => Shape::Cone([x, z], height, y),
        3 => Shape::Pyramid(height),
        _ => return -1,
    };
    let Some((cursor, points)) = data.split_first_chunk_mut::<3>() else {
        return -1;
    };
    if cursor.iter().any(|&v| v < 0) || points.len() < 24 || points.len() > i32::MAX as usize {
        return -1;
    }
    let mut written = 0;
    let next = shape.groups(*cursor, !filled, &mut |group| {
        let words = group.as_flattened();
        if words.len() > points.len() - written {
            let [x, y, z] = group[0];
            return Err([x, y.abs(), z]);
        }
        points[written..written + words.len()].copy_from_slice(words);
        written += words.len();
        Ok(())
    });
    *cursor = next.err().unwrap_or([-1, 0, 0]);
    written as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_resume_without_losing_duplicate_points_or_reordering_patterns() {
        let variants = [
            Shape::Sphere([3., 1.5, 4.]),
            Shape::Cylinder([3., 4.], 7),
            Shape::Cone([3., 4.], -7, 1.5),
            Shape::Pyramid(7),
        ];
        for (kind, shape) in variants.into_iter().enumerate() {
            let height = if kind == 2 { -7 } else { 7 };
            for filled in [false, true] {
                let mut expected = Vec::new();
                shape
                    .place(!filled, |p| {
                        expected.extend(p);
                        Ok::<(), ()>(())
                    })
                    .unwrap();
                for capacity in [27, 39, 64] {
                    let mut data = vec![0; capacity];
                    let mut actual = Vec::new();
                    while data[0] >= 0 {
                        let n = page(&mut data, kind as i32, 3., 1.5, 4., height, filled);
                        assert!(n > 0 && n % 12 == 0);
                        actual.extend_from_slice(&data[3..3 + n as usize]);
                        assert!(actual.len() <= expected.len());
                    }
                    assert_eq!(actual, expected);
                }
            }
        }
    }

    #[test]
    fn malformed_pages_are_rejected_and_empty_shapes_terminate() {
        let mut data = [0; 27];
        assert_eq!(page(&mut data[..26], 0, 1., 1., 1., 0, true), -1);
        assert_eq!(page(&mut data, 4, 0., 0., 0., 0, true), -1);
        assert_eq!(data, [0; 27]);
        assert_eq!(page(&mut data, 2, 0., 1., 1., 1, true), 0);
        assert_eq!(data[0], -1);
        assert_eq!(page(&mut data, 2, 1., 1., 1., 1, true), -1);
    }

    #[test]
    fn commands_stop_in_the_middle_of_the_first_group_on_failure() {
        let mut visits = 0;
        let result = Shape::Sphere([1.; 3]).place(false, |point| {
            assert_eq!(point, [0; 3]);
            visits += 1;
            if visits == 3 { Err("limit") } else { Ok(()) }
        });
        assert_eq!(visits, 3);
        assert_eq!(result, Err("limit"));
    }
}
