// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! One immutable coordinate snapshot per API call. Only a JDK tree-bin
//! collision requires a VM callback while Rust builds the placement order.
use super::{Point, balloon, draw_line, hollow_path, order, spline};
use fabric::java::{JDoubleArray, JIntArray, JObject, Java};

const MAX_VERTICES: usize = 65_536;
const MAX_SAMPLES: usize = 1 << 20;

// Repeated or intersecting segments can cost orders of magnitude more than
// their bounding box. Count the work before materializing any segment.
fn line(vertices: &[Point]) -> Option<Vec<Point>> {
    let mut remaining = MAX_SAMPLES;
    for &[a, b] in vertices.array_windows() {
        let steps =
            a.x.abs_diff(b.x)
                .max(a.y.abs_diff(b.y))
                .max(a.z.abs_diff(b.z));
        remaining = remaining.checked_sub(steps as usize)?.checked_sub(1)?;
    }
    Some(draw_line(vertices))
}

fn can_expand(path: &[Point], radius: f64) -> bool {
    let width = if radius < 1. { 0 } else { radius.ceil() as i32 };
    let Some(side) = (width as usize)
        .checked_mul(2)
        .and_then(|x| x.checked_add(1))
    else {
        return false;
    };
    let Some(cost) = side.checked_pow(3).and_then(|n| n.checked_mul(path.len())) else {
        return false;
    };
    // Allow a one-cell halo for the final six-neighbor shell pass.
    cost <= MAX_SAMPLES
        && path.iter().all(|p| {
            [p.x, p.y, p.z]
                .into_iter()
                .all(|n| n > i32::MIN + width && n < i32::MAX - width)
        })
}

fn plan(points: &[Point], curve: Option<[f64; 4]>, radius: f64) -> Option<Vec<Point>> {
    if !radius.is_finite() {
        return None;
    }
    let path = if let Some(params) = curve {
        spline::configured(points, params, MAX_SAMPLES as f64).ok()?
    } else {
        line(points)?
    };
    if path.is_empty() || radius <= -1. {
        // A negative integer ceiling reverses all three expansion ranges.
        return Some(Vec::new());
    }
    can_expand(&path, radius).then_some(path)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.EditPaths")]
fn draw<'a>(
    java: &mut Java<'_, 'a>,
    vertices: JObject<'a>,
    curve: JObject<'a>,
    radius: f64,
    filled: bool,
) -> fabric::Result<JObject<'a>> {
    let input = java.env.cast_local::<JIntArray>(vertices)?;
    let size = input.len(java.env)?;
    if !size.is_multiple_of(3) || size > 3 * MAX_VERTICES {
        return Ok(JObject::null());
    }
    let params = if curve.is_null() {
        None
    } else {
        let settings = java.env.cast_local::<JDoubleArray>(curve)?;
        let mut params = [0.; 4];
        if settings.len(java.env)? != params.len() {
            return Ok(JObject::null());
        }
        settings.get_region(java.env, 0, &mut params)?;
        Some(params)
    };
    let mut coordinates = vec![[0; 3]; size / 3];
    if size != 0 {
        input.get_region(java.env, 0, coordinates.as_flattened_mut())?;
    }
    let vertices: Vec<_> = coordinates
        .into_iter()
        .map(|[x, y, z]| Point::new(x, y, z))
        .collect();
    let Some(mut path) = plan(&vertices, params, radius) else {
        return Ok(JObject::null());
    };
    if !path.is_empty() {
        order::visit_java(java, &mut path)?;
        path = balloon(path, radius);
        order::visit_java(java, &mut path)?;
        if !filled {
            hollow_path(&mut path);
            order::visit_java(java, &mut path)?;
        }
    }
    let out = java.env.new_int_array(3 * path.len())?;
    if !path.is_empty() {
        let cells: Vec<_> = path.into_iter().map(|p| [p.x, p.y, p.z]).collect();
        out.set_region(java.env, 0, cells.as_flattened())?;
    }
    Ok(out.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn weighted_curve_matches_the_pinned_jvm_in_set_order() {
        // EditSessionChecks.paths uses these nodes and a non-neutral value on every axis.
        let start = Point::new(-3, 1, 2);
        let points = [start, Point::ZERO, Point::new(3, 2, -1), start];
        let mut actual = plan(&points, Some([0.2, -0.4, 0.3, 4.]), 0.).unwrap();
        assert!(order::order(&mut actual));
        assert!(order::order(&mut actual));
        let expected = [
            (-2, 1, 2),
            (-2, 0, 1),
            (-1, 0, 0),
            (0, 0, 0),
            (2, 1, -1),
            (3, 2, -1),
            (2, 2, 0),
            (-1, 1, 1),
            (-3, 1, 2),
            (-2, 1, 1),
            (1, 0, 0),
            (3, 1, -1),
            (0, 2, 0),
            (-1, 0, 1),
            (1, 1, -1),
            (2, 2, -1),
            (1, 2, 0),
            (0, 2, 1),
        ];
        assert_eq!(actual, expected.map(|(x, y, z)| Point::new(x, y, z)));
    }

    #[test]
    fn paths_are_bounded_before_rasterization() {
        let edge = Point::new(i32::MAX, 0, 0);
        let zero = Point::ZERO;
        assert!(line(&[zero, edge]).is_none());
        assert!(line(&[edge, Point::new(i32::MIN, 0, 0)]).is_none());
        assert!(plan(&[edge, edge], None, 0.).is_none());
        for radius in [1e10, f64::MAX, f64::NAN, f64::INFINITY] {
            assert!(plan(&[zero, zero], None, radius).is_none());
        }
        assert!(plan(&[zero, zero], None, -1.).unwrap().is_empty());
        assert_eq!(plan(&[zero, zero], None, -0.9).unwrap(), [zero]);
        assert_eq!(plan(&[zero, zero], None, 0.).unwrap(), [zero]);
        for quality in [-0.0, -1., f64::NAN, f64::INFINITY, 1e15] {
            assert!(plan(&[zero, Point::EAST], Some([0., 0., 0., quality]), 0.).is_none());
        }
        assert_eq!(
            plan(&[zero, Point::EAST], Some([0., 0., 0., 0.]), 0.).unwrap(),
            [zero]
        );
    }
}
