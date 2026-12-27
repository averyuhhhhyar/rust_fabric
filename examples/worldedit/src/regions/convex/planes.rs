// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared convex face math. JVM triangles can be fractional and remain
//! mutable objects; native calls borrow only their coordinates for one pass.

type Vec3 = [f64; 3];
type Equation = [f64; 4];

pub(super) fn plane(a: Vec3, b: Vec3, c: Vec3) -> Equation {
    let delta = |p: Vec3| [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let [x, y, z] = delta(b);
    let [u, v, w] = delta(c);
    let cross = [y * w - z * v, z * u - x * w, x * v - y * u];
    let length = cross.iter().map(|n| n * n).sum::<f64>().sqrt();
    let [nx, ny, nz] = cross.map(|n| n / length);
    let dot = |[x, y, z]: Vec3| nx * x + ny * y + nz * z;
    [nx, ny, nz, dot(a).max(dot(b)).max(dot(c))]
}

pub(super) fn above([nx, ny, nz, limit]: Equation, [x, y, z]: Vec3) -> bool {
    nx * x + ny * y + nz * z > limit
}

pub(super) fn collinear(a: [i32; 3], b: [i32; 3], c: [i32; 3]) -> bool {
    let delta = |p: [i32; 3]| {
        [
            p[0].wrapping_sub(a[0]),
            p[1].wrapping_sub(a[1]),
            p[2].wrapping_sub(a[2]),
        ]
    };
    let [x, y, z] = delta(b);
    let [u, v, w] = delta(c);
    y.wrapping_mul(w) == z.wrapping_mul(v)
        && z.wrapping_mul(u) == x.wrapping_mul(w)
        && x.wrapping_mul(v) == y.wrapping_mul(u)
}

/// WorldEdit's linked set toggles unoriented edges while retaining the
/// original orientation and insertion order of each surviving edge.
pub(super) fn toggle<T: Eq, Id>(border: &mut Vec<(T, T, Id)>, a: T, b: T, id: Id) {
    let same = |(u, v, _): &(T, T, Id)| (*u == a && *v == b) || (*u == b && *v == a);
    if let Some(i) = border.iter().position(same) {
        border.remove(i);
    } else {
        border.push((a, b, id));
    }
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.HullPlanes", abi = "panama")]
fn aligned(points: &[i32]) -> bool {
    let ([a, b, c], []) = points.as_chunks::<3>() else {
        return false;
    };
    collinear(*a, *b, *c)
}

fn triangle([a, b, c, d, e, f, g, h, i]: [f64; 9]) -> [Vec3; 3] {
    [[a, b, c], [d, e, f], [g, h, i]]
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.HullPlanes", abi = "panama")]
fn side(points: &[f64], x: f64, y: f64, z: f64) -> i32 {
    let ([face], []) = points.as_chunks::<9>() else {
        return -2;
    };
    let [a, b, c] = triangle(*face);
    let [nx, ny, nz, limit] = plane(a, b, c);
    let distance = nx * x + ny * y + nz * z;
    // Degenerate triangles compare neither above nor below.
    i32::from(distance > limit) - i32::from(distance < limit)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.HullPlanes", abi = "panama")]
fn prepare(points: &[f64], equations: &mut [f64]) -> bool {
    let (faces, tail) = points.as_chunks::<9>();
    let (output, excess) = equations.as_chunks_mut::<4>();
    if !tail.is_empty() || !excess.is_empty() || faces.len() != output.len() {
        return false;
    }
    for (&face, eq) in faces.iter().zip(output) {
        let [a, b, c] = triangle(face);
        *eq = plane(a, b, c);
    }
    true
}

/// Return the first rejecting face, -1 inside, -2 malformed. A copied
/// selection may retain the initial face for one more rejection even after
/// it has left the mesh. That optional final plane is tested only as a hint.
#[fabric::java_export(class = "dev.rustfabric.worldedit.HullPlanes", abi = "panama")]
fn reject(equations: &[f64], active: i32, hint: i32, x: f64, y: f64, z: f64) -> i32 {
    let (planes, tail) = equations.as_chunks::<4>();
    let Some(faces) = planes.get(..active as usize) else {
        return -2;
    };
    if !tail.is_empty() || planes.len() - faces.len() > 1 || hint < -1 {
        return -2;
    }
    let point = [x, y, z];
    if hint >= 0 {
        let Some(&eq) = planes.get(hint as usize) else {
            return -2;
        };
        if above(eq, point) {
            return hint;
        }
    }
    faces
        .iter()
        .position(|&eq| above(eq, point))
        .map_or(-1, |i| i as i32)
}

// Vector3 is a Java record. Signed zero is significant, NaN payloads are not.
fn key(v: Vec3) -> [u64; 3] {
    v.map(|n| {
        if n.is_nan() {
            f64::NAN.to_bits()
        } else {
            n.to_bits()
        }
    })
}

/// One pass per insertion. The first N slots indicate removed faces; the
/// rest hold up to 3N surviving directed edge indices into the original list.
#[fabric::java_export(class = "dev.rustfabric.worldedit.HullPlanes", abi = "panama")]
fn horizon(points: &[f64], changes: &mut [i32], x: f64, y: f64, z: f64) -> i32 {
    let (faces, tail) = points.as_chunks::<9>();
    if !tail.is_empty() || changes.len() != 4 * faces.len() || changes.len() > i32::MAX as usize {
        return -1;
    }
    let (removed, order) = changes.split_at_mut(faces.len());
    let mut border = Vec::new();
    if border.try_reserve_exact(order.len()).is_err() {
        return -1;
    }
    for (i, (&face, discard)) in faces.iter().zip(removed).enumerate() {
        let [a, b, c] = triangle(face);
        *discard = i32::from(above(plane(a, b, c), [x, y, z]));
        if *discard != 0 {
            let [a, b, c] = [a, b, c].map(key);
            for (edge, (u, v)) in [(a, b), (b, c), (c, a)].into_iter().enumerate() {
                toggle(&mut border, u, v, (3 * i + edge) as i32);
            }
        }
    }
    let count = border.len() as i32;
    for (slot, (_, _, id)) in order.iter_mut().zip(border) {
        *slot = id;
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_share_edges_in_either_orientation() {
        let mesh = [
            0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 1., 0., 1., 0., 0., 1., 1., 0.,
        ];
        let mut slots = [99; 8];
        assert_eq!(horizon(&mesh[..17], &mut slots, 0., 0., 1.), -1);
        assert_eq!(horizon(&mesh, &mut slots[..7], 0., 0., 1.), -1);
        assert_eq!(slots, [99; 8]);
        assert_eq!(horizon(&mesh, &mut slots, 0., 0., 1.), 4);
        assert_eq!(slots, [1, 1, 0, 2, 4, 5, 99, 99]);
    }

    #[test]
    fn an_obsolete_hint_is_not_part_of_the_active_mesh() {
        let mut eq = [99.; 4];
        let triangle = [0., 0., 0., 1., 0., 0., 0., 1., 0.];
        assert!(!prepare(&triangle[..8], &mut eq));
        assert_eq!(eq, [99.; 4]);
        assert!(prepare(&triangle, &mut eq));
        assert_eq!(reject(&eq, 0, 0, 0., 0., 1.), 0);
        assert_eq!(reject(&eq, 0, -1, 0., 0., 1.), -1);
        assert_eq!(reject(&eq, 1, -1, 0., 0., 1.), 0);
        assert_eq!(reject(&eq, 1, 1, 0., 0., 1.), -2);
        assert_eq!(reject(&eq, -1, 0, 0., 0., 1.), -2);
        assert_eq!(side(&[0.; 9], 0., 1., 0.), 0);
    }
}
