// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! WorldEdit visits a new HashSet<BlockVector3> after each of line/spline
//! sampling, expansion and shell extraction. A partial edit under //limit
//! exposes the iteration order, even for a single material.
use super::{HashSet, Point, Result};
use fabric::{
    java::{JObject, Java},
    server::commands::Context,
};

#[derive(Default)]
pub(super) struct Path {
    seen: HashSet<Point>,
    pub(super) points: Vec<Point>,
}

impl Path {
    pub(super) fn insert(&mut self, point: Point) {
        if self.seen.insert(point) {
            self.points.push(point);
        }
    }
}

fn spread(p: Point) -> u32 {
    // Java's (x, y, z) record hash, then HashMap's high-bit mixing.
    let hash = (p.x as u32)
        .wrapping_mul(31)
        .wrapping_add(p.y as u32)
        .wrapping_mul(31)
        .wrapping_add(p.z as u32);
    hash ^ (hash >> 16)
}

// Track the actual growth of a default-constructed JDK HashSet. A ninth
// entry in a bucket triggers an early resize below capacity 64 and converts
// the list to a tree otherwise. Partitioning lists on resize is stable.
fn buckets(points: &[Point]) -> Option<Vec<u32>> {
    let mut counts = vec![0; 16];
    for (i, &p) in points.iter().enumerate() {
        let capacity = counts.len();
        let bucket = spread(p) as usize & (capacity - 1);
        counts[bucket] += 1;
        let collision = counts[bucket] > 8;
        if collision && capacity >= 64 {
            return None;
        }
        if collision || i + 1 > 3 * capacity / 4 {
            counts.resize(2 * capacity, 0);
            counts.fill(0);
            for &previous in &points[..=i] {
                counts[spread(previous) as usize & (2 * capacity - 1)] += 1;
            }
        }
    }
    Some(counts)
}

pub(super) fn order(points: &mut [Point]) -> bool {
    let Some(mut offsets) = buckets(points) else {
        return false;
    };
    let mask = offsets.len() - 1;
    let mut start = 0;
    for offset in &mut offsets {
        let count = *offset;
        *offset = start;
        start += count;
    }
    let mut sorted = vec![Point::ZERO; points.len()];
    for &p in points.iter() {
        let index = &mut offsets[spread(p) as usize & mask];
        sorted[*index as usize] = p;
        *index += 1;
    }
    points.copy_from_slice(&sorted);
    true
}

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.PathOrder",
    name = "sort",
    descriptor = "([I)V"
)]
fn sort(java: &mut Java, coordinates: &JObject<'_>) -> fabric::Result<()> {}

pub(in crate::command) fn visit(source: &mut Context, points: &mut [Point]) -> Result<()> {
    source.with_java(|java| visit_java(java, points))?;
    Ok(())
}

pub(super) fn visit_java(java: &mut Java, points: &mut [Point]) -> fabric::Result<()> {
    if order(points) {
        return Ok(());
    }
    // Tree bins move roots to the front and insert after the parent. Let
    // the running JDK handle this rare case in one batch. Exact record hash
    // ties in such bins can depend on object identity, even in WorldEdit.
    let mut xyz: Vec<_> = points.iter().map(|p| [p.x, p.y, p.z]).collect();
    let cells = xyz.as_flattened_mut();
    let work = java.env.new_int_array(cells.len())?;
    work.set_region(java.env, 0, cells)?;
    sort(java, &work)?;
    work.get_region(java.env, 0, cells)?;
    for (at, [x, y, z]) in points.iter_mut().zip(xyz) {
        *at = Point::new(x, y, z);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn collision_thresholds_change_capacity_before_the_load_factor_does() {
        let points: Vec<_> = (0..11).map(|i| Point::new(i, 2 * i, i)).collect();
        for (n, capacity) in [(8, 16), (9, 32), (10, 64)] {
            assert_eq!(buckets(&points[..n]).unwrap().len(), capacity);
        }
        assert!(buckets(&points).is_none());
    }

    #[test]
    fn record_hash_wraps_and_mixes_unsigned_high_bits() {
        for p in [
            Point::new(-16750809, 155, 28322196),
            Point::new(31, 159, 30),
        ] {
            let h = (961 * i64::from(p.x) + 31 * i64::from(p.y) + i64::from(p.z)) as u32;
            assert_eq!(spread(p), h ^ (h >> 16));
        }
    }
}
