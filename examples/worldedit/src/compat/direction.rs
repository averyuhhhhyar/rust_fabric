// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::util::direction::Direction;

/// One transfer when the JVM first requests vectors or rotation indices.
#[fabric::java_export(class = "dev.rustfabric.worldedit.DirectionValues", abi = "panama")]
fn table(vectors: &mut [f64], blocks: &mut [i32]) -> bool {
    let count = Direction::ALL.len();
    if vectors.len() != count * 3 || blocks.len() != count * 4 {
        return false;
    }
    for d in Direction::ALL {
        let n = d as usize;
        vectors[3 * n..3 * n + 3].copy_from_slice(&d.unit());
        let p = d.block();
        blocks[4 * n..4 * n + 4].copy_from_slice(&[
            p.x,
            p.y,
            p.z,
            d.rotation().map_or(-1, i32::from),
        ]);
    }
    true
}

/// A single scalar crossing per explicit actor heading query.
#[fabric::java_export(class = "dev.rustfabric.worldedit.DirectionValues")]
fn facing(yaw: f32, pitch: f32, offset: i32) -> i32 {
    Direction::facing(yaw, pitch, offset as f32).map_or(-1, |d| d as i32)
}

/// JVM Flag fields are writable. Instances capture their categories at
/// enum initialization, but the vertical projection uses the live flag.
#[fabric::java_export(class = "dev.rustfabric.worldedit.DirectionValues")]
fn closest(x: f64, y: f64, z: f64, flags: i32, vertical: i32, first: i64, second: i64) -> i32 {
    Direction::closest([x, y, z], flags & vertical != 0, |d| {
        use Direction::*;
        let category = match d {
            North | East | South | West => (first >> 32) as i32,
            NorthEast | NorthWest | SouthEast | SouthWest => first as i32,
            Up | Down => second as i32,
            _ => (second >> 32) as i32,
        };
        (!flags & category) <= 0
    })
    .map_or(-1, |d| d as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tables_are_atomic_and_cover_each_rotation_once() {
        let mut xyz = [-7.; 54];
        let mut cells = [-7; 72];
        assert!(!table(&mut xyz[..53], &mut cells));
        assert!(!table(&mut xyz, &mut cells[..71]));
        assert_eq!(xyz, [-7.; 54]);
        assert_eq!(cells, [-7; 72]);
        assert!(table(&mut xyz, &mut cells));
        let mut rotations: Vec<_> = cells.as_chunks::<4>().0.iter().map(|v| v[3]).collect();
        rotations.sort_unstable();
        assert_eq!(
            rotations,
            [-1].into_iter().chain(-1..16).collect::<Vec<_>>()
        );
        assert_eq!(
            closest(0., 1., 0., 8, 8, (1_i64 << 32) | 2, (4_i64 << 32) | 8),
            4
        );
    }
}
