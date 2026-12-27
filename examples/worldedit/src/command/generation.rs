// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! GenerationCommands and EditSession shape algorithms. Keep Java's signed
//! symmetry order and duplicate axis points, which affect counts and patterns.
mod geometry;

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
    geometry::Shape::Sphere(radius).place(hollow, |[x, y, z]| place(Point::new(x, y, z)))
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
    geometry::Shape::Cylinder(radius, height).place(hollow, |[x, y, z]| place(Point::new(x, y, z)))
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
    radius: [f64; 2],
    height: i32,
    thickness: Option<f64>,
    mut place: impl FnMut(Point) -> Result<()>,
) -> Result<()> {
    geometry::Shape::Cone(radius, height, thickness.unwrap_or_default())
        .place(thickness.is_some(), |[x, y, z]| place(Point::new(x, y, z)))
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
    geometry::Shape::Pyramid(height).place(hollow, |[x, y, z]| place(Point::new(x, y, z)))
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
