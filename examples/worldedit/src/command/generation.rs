// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! GenerationCommands and EditSession shape algorithms. Keep Java's signed
//! symmetry order and duplicate axis points, which affect counts and patterns.
use super::{
    Arguments, Call,
    arguments::{double, integer},
};
use crate::{Error, Result, math::BlockVector3 as Point, regions::CuboidRegion};

fn radii<const N: usize>(args: &mut Arguments, minimum: f64) -> Result<[f64; N]> {
    let expected = format!("up to {N} comma separated values of: any double");
    let components = args
        .required("<radii>")?
        .split(',')
        .map(|s| double(s, "<radii>", &expected).map(|r| r.max(minimum)))
        .collect::<Result<Vec<_>>>()?;
    match components.as_slice() {
        [radius] => Ok([*radius; N]),
        values => values.try_into().map_err(|_| {
            Error::message(format!("You must either specify 1 or {N} radius values."))
        }),
    }
}

pub(super) fn check_size(half: Point, height: i32) -> Result<()> {
    let min = Point::new(-half.x, 0, -half.z);
    let max = Point::new(half.x, height.saturating_sub(1).max(0), half.z);
    CuboidRegion::new(min, max).checked_len()?;
    Ok(())
}

pub(super) fn sphere(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let mut pattern = call.pattern(args)?;
    let radius = radii::<3>(args, 0.)?;
    args.finish()?;
    call.check_radius(radius.into_iter().fold(0., f64::max))?;
    let hollow = call.literal == "/hsphere" || args.flag('h');
    let mut origin = call.origin()?;
    if args.flag('r') {
        origin = origin + Point::UP * (radius[1] as i32);
    }
    let [x, y, z] = radius.map(|r| (r + 0.5).ceil() as i32);
    check_size(Point::new(x, y, z), y.saturating_mul(2).saturating_add(1))?;
    let position = super::navigation::free_position(call, Point::floor(call.pos))?;
    let affected = call.edit(|edit| {
        make_sphere(radius, hollow, |offset| {
            edit.set_pattern(origin + offset, &mut pattern, None)
        })
    })?;
    position.apply(call)?;
    call.info(format!("{affected} blocks have been created."))
}

pub(super) fn make_sphere(
    radius: [f64; 3],
    hollow: bool,
    mut place: impl FnMut(Point) -> Result<()>,
) -> Result<()> {
    let [rx, ry, rz] = radius.map(|r| r + 0.5);
    let (ix, iy, iz) = (1. / rx, 1. / ry, 1. / rz);
    let squared = |v: f64| v * v;
    for x in 0..=rx.ceil() as i32 {
        let xx = squared(f64::from(x) * ix);
        let xx1 = squared(f64::from(x + 1) * ix);
        if xx > 1. {
            break;
        }
        for y in 0..=ry.ceil() as i32 {
            let yy = squared(f64::from(y) * iy);
            let yy1 = squared(f64::from(y + 1) * iy);
            if xx + yy > 1. {
                break;
            }
            for z in 0..=rz.ceil() as i32 {
                let zz = squared(f64::from(z) * iz);
                if xx + yy + zz > 1. {
                    break;
                }
                if hollow
                    && xx1 + yy + zz <= 1.
                    && xx + yy1 + zz <= 1.
                    && xx + yy + squared(f64::from(z + 1) * iz) <= 1.
                {
                    continue;
                }
                for point in [
                    Point::new(x, y, z),
                    Point::new(-x, y, z),
                    Point::new(x, -y, z),
                    Point::new(x, y, -z),
                    Point::new(-x, -y, z),
                    Point::new(x, -y, -z),
                    Point::new(-x, y, -z),
                    Point::new(-x, -y, -z),
                ] {
                    place(point)?;
                }
            }
        }
    }
    Ok(())
}

/// EditSession.makeCylinder moves the base first, then clamps the base
/// to the floor. A downward brush therefore keeps its full height there.
pub(super) fn cylinder_height(origin: &mut Point, height: i32, floor: i32, ceiling: i32) -> i32 {
    let Some(size) = height.checked_abs() else {
        // Java's negation of Integer.MIN_VALUE stays negative, so no rows run.
        return 0;
    };
    if height < 0 {
        origin.y = origin.y.saturating_sub(size);
    }
    origin.y = origin.y.max(floor);
    size.min(ceiling.saturating_sub(origin.y).saturating_add(1))
        .max(0)
}

pub(super) fn cylinder(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let mut pattern = call.pattern(args)?;
    let radius = radii::<2>(args, 1.)?;
    let height = args.integer("[height]", 1)?;
    args.finish()?;
    call.check_radius(radius[0].max(radius[1]).max(f64::from(height)))?;
    let hollow = call.literal == "/hcyl" || args.flag('h');
    let mut origin = call.origin()?;
    let height = cylinder_height(&mut origin, height, call.pos.min_y, call.pos.max_y);
    check_size(
        Point::new(radius[0].ceil() as i32, 0, radius[1].ceil() as i32),
        height,
    )?;
    let affected = call.edit(|edit| {
        make_cylinder(radius, height, hollow, |offset| {
            edit.set_pattern(origin + offset, &mut pattern, None)
        })
    })?;
    call.info(format!("{affected} blocks have been created."))
}

pub(super) fn make_cylinder(
    radius: [f64; 2],
    height: i32,
    hollow: bool,
    mut place: impl FnMut(Point) -> Result<()>,
) -> Result<()> {
    let [rx, rz] = radius.map(|r| r + 0.5);
    let (ix, iz) = (1. / rx, 1. / rz);
    let squared = |v: f64| v * v;
    for x in 0..=rx.ceil() as i32 {
        let xx = squared(f64::from(x) * ix);
        if xx > 1. {
            break;
        }
        for z in 0..=rz.ceil() as i32 {
            let zz = squared(f64::from(z) * iz);
            if xx + zz > 1. {
                break;
            }
            if hollow
                && squared(f64::from(x + 1) * ix) + zz <= 1.
                && xx + squared(f64::from(z + 1) * iz) <= 1.
            {
                continue;
            }
            for y in 0..height {
                quadrants(x, y, z, &mut place)?;
            }
        }
    }
    Ok(())
}

fn quadrants(x: i32, y: i32, z: i32, place: &mut impl FnMut(Point) -> Result<()>) -> Result<()> {
    for (dx, dz) in [(x, z), (-x, z), (x, -z), (-x, -z)] {
        place(Point::new(dx, y, dz))?;
    }
    Ok(())
}

pub(super) fn cone(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let mut pattern = call.pattern(args)?;
    let radius = radii::<2>(args, 1.)?;
    let height = args.integer("[height]", 1)?;
    let thickness = double(args.next().unwrap_or("1"), "[thickness]", "any double")?;
    args.finish()?;
    call.check_radius(radius[0].max(radius[1]).max(f64::from(height)))?;
    let origin = call.origin()?;
    let layers = height.wrapping_abs();
    // Math.abs(Integer.MIN_VALUE) stays negative, so Java visits no layers.
    if layers > 0 {
        check_size(
            Point::new(radius[0].ceil() as i32, 0, radius[1].ceil() as i32),
            layers,
        )?;
    }
    let count = call.edit(|edit| {
        make_cone(
            radius,
            height,
            args.flag('h').then_some(thickness),
            |offset| edit.set_pattern(origin + offset, &mut pattern, None),
        )
    })?;
    call.info(format!("{count} blocks have been created."))
}

fn make_cone(
    [rx, rz]: [f64; 2],
    height: i32,
    thickness: Option<f64>,
    mut place: impl FnMut(Point) -> Result<()>,
) -> Result<()> {
    let layers = height.wrapping_abs();
    let height2 = f64::from(height).powi(2);
    let x2 = rx * rx;
    let z2 = rz * rz;
    for y in 0..layers {
        let taper = f64::from(y - layers).powi(2) / height2;
        for x in 0..=rx.ceil() as i32 {
            let xx = f64::from(x).powi(2) / x2;
            // Once a nonnegative coordinate passes the surface, no larger
            // coordinate on the same axis can be inside it.
            if xx > taper {
                break;
            }
            for z in 0..=rz.ceil() as i32 {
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
                quadrants(x, if height < 0 { -y } else { y }, z, &mut place)?;
            }
        }
    }
    Ok(())
}

pub(super) fn pyramid(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let mut pattern = call.pattern(args)?;
    let height = integer(args.required("<size>")?, "<size>")?.max(0);
    args.finish()?;
    call.check_radius(height)?;
    check_size(Point::new(height, 0, height), height)?;
    let hollow = args.flag('h') || call.literal == "/hpyramid";
    let origin = call.origin()?;
    let position = super::navigation::free_position(call, Point::floor(call.pos))?;
    let affected = call.edit(|edit| {
        make_pyramid(height, hollow, |offset| {
            edit.set_pattern(origin + offset, &mut pattern, None)
        })
    })?;
    position.apply(call)?;
    call.info(format!("{affected} blocks have been created."))
}

fn make_pyramid(
    height: i32,
    hollow: bool,
    mut place: impl FnMut(Point) -> Result<()>,
) -> Result<()> {
    for y in 0..height {
        let size = height - 1 - y;
        for x in 0..=size {
            for z in 0..=size {
                if !hollow || z == size || x == size {
                    quadrants(x, y, z, &mut place)?;
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn sphere_counts_both_attempts_and_distinct_blocks() {
        for (radius, hollow, attempts, unique) in [
            ([3.; 3], false, 312, 179),
            ([3.; 3], true, 152, 98),
            ([0.; 3], false, 8, 1),
            ([1.5; 3], false, 88, 33),
            ([2., 3., 4.], false, 312, 171),
        ] {
            let mut out = Vec::new();
            make_sphere(radius, hollow, |p| {
                out.push(p);
                Ok(())
            })
            .unwrap();
            assert_eq!(out.len(), attempts);
            assert_eq!(out.into_iter().collect::<HashSet<_>>().len(), unique);
        }
    }

    #[test]
    fn cones_preserve_peak_axis_duplicates_and_signed_layer_order() {
        let visits = |radius, height, thickness| {
            let mut points = Vec::new();
            make_cone(radius, height, thickness, |point| {
                points.push(point);
                Ok(())
            })
            .unwrap();
            points
        };
        let unit = visits([1., 1.], 1, None);
        assert_eq!(unit.len(), 12);
        assert_eq!(unit, visits([1., 1.], 1, Some(1.)));
        assert_eq!(unit.into_iter().collect::<HashSet<_>>().len(), 5);
        let hollow = visits([3., 2.], 4, Some(0.6));
        let inverse = visits([3., 2.], -4, Some(0.6));
        assert_eq!(visits([3., 3.], 4, None).len(), 96);
        assert_eq!(visits([2., 2.], 4, None).len(), 56);
        assert_eq!(visits([2., 2.], 2, Some(5.)).len(), 36);
        assert_eq!(visits([3., 2.], 4, Some(0.5)).len(), 24);
        assert_eq!(visits([3., 2.], -4, Some(1.)).len(), 40);
        assert_eq!(hollow.len(), 36);
        assert!(
            inverse
                .into_iter()
                .eq(hollow.iter().map(|p| Point::new(p.x, -p.y, p.z)))
        );
        for height in [0, i32::MIN] {
            assert!(visits([1., 1.], height, None).is_empty());
        }
    }

    #[test]
    fn cylinder_and_pyramid_preserve_axis_multiplicity() {
        for (hollow, expected) in [(false, 64), (true, 32)] {
            let mut count = 0;
            make_cylinder([2., 2.], 2, hollow, |_| {
                count += 1;
                Ok(())
            })
            .unwrap();
            assert_eq!(count, expected);
        }
        let mut count = 0;
        make_pyramid(4, true, |_| {
            count += 1;
            Ok(())
        })
        .unwrap();
        assert_eq!(count, 64);
    }
}
