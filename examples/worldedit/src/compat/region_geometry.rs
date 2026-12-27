// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! JVM callers retain their mutable lists, vectors, bounds and iterator state.
//! Borrow primitive coordinates for one operation, never Java references.

use crate::math::BlockVector3 as Point;
use crate::regions::{CuboidRegion, polygonal_2d};

fn vertices(xz: &[i32]) -> Option<&[[i32; 2]]> {
    let (pairs, tail) = xz.as_chunks::<2>();
    tail.is_empty().then_some(pairs)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.RegionGeometry", abi = "panama")]
fn volume(xz: &[i32], min_y: i32, max_y: i32) -> i64 {
    vertices(xz)
        .and_then(|vertices| polygonal_2d::volume_from_pairs(vertices, min_y, max_y))
        .and_then(|n| i64::try_from(n).ok())
        .unwrap_or(-1)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.RegionGeometry", abi = "panama")]
fn contains(xz: &[i32], x: i32, z: i32) -> i32 {
    match vertices(xz) {
        Some(vertices) => i32::from(polygonal_2d::contains_in_pairs(vertices, x, z)),
        None => -1,
    }
}

// Resume X,Z,Y traversal without rescanning earlier pages or computing the
// total volume. The first row and plane can both be partial.
fn resume(bounds: CuboidRegion, start: Point) -> impl Iterator<Item = Point> {
    let (min, max) = (bounds.min(), bounds.max());
    let row = CuboidRegion::new(start, Point::new(max.x, start.y, start.z));
    let plane = (start.z < max.z).then(|| {
        CuboidRegion::new(
            Point::new(min.x, start.y, start.z + 1),
            Point::new(max.x, start.y, max.z),
        )
    });
    let rest =
        (start.y < max.y).then(|| CuboidRegion::new(Point::new(min.x, start.y + 1, min.z), max));
    [Some(row), plane, rest]
        .into_iter()
        .flatten()
        .flat_map(CuboidRegion::points)
}

/// The first ten ints hold inclusive bounds, next candidate XYZ, and a
/// continuation flag. Each remaining triple can hold one accepted point.
/// Limit work by candidates, not accepted cells, even for a sparse polygon.
#[fabric::java_export(class = "dev.rustfabric.worldedit.RegionGeometry", abi = "panama")]
fn page(xz: &[i32], polygon: bool, frame: &mut [i32]) -> i32 {
    let [x0, y0, z0, x1, y1, z1, x, y, z, more, data @ ..] = frame else {
        return -1;
    };
    let (slots, tail) = data.as_chunks_mut::<3>();
    if !tail.is_empty() || slots.is_empty() || slots.len() > 4096 || *more != 1 {
        return -1;
    }
    let min = Point::new(*x0, *y0, *z0);
    let max = Point::new(*x1, *y1, *z1);
    let bounds = CuboidRegion::new(min, max);
    let start = Point::new(*x, *y, *z);
    if bounds.min() != min || !bounds.contains(start) || (!polygon && !xz.is_empty()) {
        return -1;
    }
    let Some(vertices) = vertices(xz) else {
        return -1;
    };
    let outline = polygonal_2d::Outline::new(vertices);
    let mut candidates = resume(bounds, start);
    let mut count = 0;
    for p in candidates.by_ref().take(slots.len()) {
        if !polygon || outline.contains(p.x, p.z) {
            slots[count] = [p.x, p.y, p.z];
            count += 1;
        }
    }
    if let Some(next) = candidates.next() {
        (*x, *y, *z) = (next.x, next.y, next.z);
    } else {
        *more = 0;
    }
    count as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_can_skip_many_flat_edges_without_losing_the_diagonal() {
        let mut xz: Vec<i32> = (0..=80).flat_map(|x| [x, 0]).collect();
        xz.extend([80, 80]);
        let mut frame = [0; 10 + 3 * 9];
        frame[..10].copy_from_slice(&[39, 1, 39, 41, 1, 41, 39, 1, 39, 1]);
        assert_eq!(page(&xz, true, &mut frame), 6);
        assert_eq!(frame[9], 0);
        assert_eq!(
            &frame[10..28],
            &[
                39, 1, 39, 40, 1, 39, 41, 1, 39, 40, 1, 40, 41, 1, 40, 41, 1, 41
            ]
        );
    }

    #[test]
    fn borrowed_coordinates_match_selection_geometry_on_every_page() {
        // Concave polygon with an indentation on the last two rows.
        let points = [(-3, -2), (4, -2), (4, 3), (1, 3), (1, 1), (-3, 1)];
        let flat: Vec<_> = points.iter().flat_map(|&(x, z)| [x, z]).collect();
        let pairs = vertices(&flat).unwrap();
        assert_eq!(pairs.as_ptr().cast::<i32>(), flat.as_ptr());
        let bounds = CuboidRegion::new(Point::new(-3, -1, -2), Point::new(4, 1, 3));
        let expected: Vec<_> = bounds
            .points()
            .filter(|p| polygonal_2d::contains(&points, p.x, p.z))
            .collect();
        assert_eq!(expected.len(), (8 * 6 - 4 * 2) * 3);
        assert_eq!(volume(&flat, -1, 1), expected.len() as i64);
        for size in [1, 7, 48, 1024] {
            let mut frame = vec![0; 10 + 3 * size];
            frame[..10].copy_from_slice(&[-3, -1, -2, 4, 1, 3, -3, -1, -2, 1]);
            let mut actual = Vec::new();
            for _ in 0..bounds.volume() {
                let count = page(&flat, true, &mut frame);
                assert!((0..=size as i32).contains(&count));
                let records = frame[10..].as_chunks::<3>().0;
                for &[x, y, z] in &records[..count as usize] {
                    actual.push(Point::new(x, y, z));
                }
                if frame[9] == 0 {
                    break;
                }
            }
            assert_eq!(frame[9], 0);
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn resume_reuses_the_complete_axis_order_at_every_offset() {
        for x in 0..4 {
            for y in 0..4 {
                for z in 0..4 {
                    let bounds = CuboidRegion::new(Point::new(-x, -y, -z), Point::new(x, y, z));
                    let points: Vec<_> = bounds.points().collect();
                    for (index, &first) in points.iter().enumerate() {
                        assert!(resume(bounds, first).eq(points[index..].iter().copied()));
                    }
                }
            }
        }
        let last = Point::new(i32::MAX, i32::MAX, i32::MAX);
        assert!(resume(CuboidRegion::new(Point::ZERO, last), last).eq([last]));
    }

    #[test]
    fn invalid_pages_are_atomic_and_sparse_pages_advance() {
        let vertices = [1, 0, 2, 0, 2, 1];
        let mut frame = [0, 0, 0, 2, 0, 1, 0, 0, 0, 1, -1, -1, -1];
        let before = frame;
        assert_eq!(page(&vertices, true, &mut frame[..9]), -1);
        assert_eq!(page(&vertices, true, &mut frame[..12]), -1);
        assert_eq!(page(&vertices[..5], true, &mut frame), -1);
        assert_eq!(page(&vertices, false, &mut frame), -1);
        assert_eq!(frame, before);
        assert_eq!(page(&vertices, true, &mut frame), 0);
        assert_eq!(&frame[6..10], &[1, 0, 0, 1]);
        assert_eq!(page(&vertices, true, &mut frame), 1);
        assert_eq!(&frame[10..], &[1, 0, 0]);
        assert_eq!(volume(&vertices, -1, 1), 9);
        assert_eq!(contains(&vertices, 1, 1), 0);
        assert_eq!(volume(&[1], 0, 1), -1);
        assert_eq!(contains(&[1], 1, 1), -1);
    }
}
