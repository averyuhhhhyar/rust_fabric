// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! RegionShape uses a one-cell halo. Cache membership in Rust for this
//! invocation. The corresponding BaseBlock references stay on their owner
//! in the JVM, including the pinned cache across calls to generate().
mod hollow;
use super::{Point, shell};
use fabric::java::{JIntArray, JObject, Java};

const SKIP: i32 = -1;
const SOLID: i32 = -2;
const FAILED: i32 = -3;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Cell {
    Unknown,
    Outside,
    Inside,
}

struct Grid {
    minimum: Point,
    width: usize,
    height: usize,
    depth: usize,
    cells: Vec<Cell>,
}

impl Grid {
    fn new(bounds: [i32; 6]) -> Option<Self> {
        Self::bounded(bounds, 16 * 1024 * 1024)
    }

    fn bounded([x, y, z, a, b, c]: [i32; 6], limit: usize) -> Option<Self> {
        let side = |start: i32, end: i32| {
            usize::try_from(end.checked_sub(start)?)
                .ok()?
                .checked_add(3)
        };
        let width = side(x, a)?;
        let height = side(y, b)?;
        let depth = side(z, c)?;
        let size = width.checked_mul(depth)?.checked_mul(height)?;
        // Padded object references live in the VM for as long as the shape.
        if size > limit {
            return None;
        }
        Some(Self {
            minimum: Point::new(x, y, z),
            width,
            height,
            depth,
            cells: vec![Cell::Unknown; size],
        })
    }

    fn index(&self, point: Point) -> Option<usize> {
        let offset = |p: i32, base: i32| p.wrapping_sub(base).wrapping_add(1) as usize;
        let x = offset(point.x, self.minimum.x);
        let y = offset(point.y, self.minimum.y);
        let z = offset(point.z, self.minimum.z);
        if y >= self.height || z >= self.depth || x >= self.width {
            return None;
        }
        Some((x * self.depth + z) * self.height + y)
    }

    // A foreign pattern can change the world, throw, return null or change
    // the next membership result. Send only the unknown probes up to the
    // first known outside cell. The JVM stops at its first miss as well.
    fn material(
        &mut self,
        position: Point,
        query: impl FnOnce(&[[i32; 4]]) -> fabric::Result<i32>,
    ) -> fabric::Result<i32> {
        let Some(center) = self.index(position) else {
            return Ok(FAILED);
        };
        let mut probes = [[0; 4]; 7];
        let mut used = 0;
        let mut exposed = false;
        for point in std::iter::once(position).chain(shell::neighbors(position)) {
            let Some(index) = self.index(point) else {
                return Ok(FAILED);
            };
            match self.cells[index] {
                Cell::Inside => {}
                Cell::Outside => {
                    exposed = true;
                    break;
                }
                Cell::Unknown => {
                    probes[used] = [index as i32, point.x, point.y, point.z];
                    used += 1;
                }
            }
        }
        if used != 0 {
            let accepted = query(&probes[..used])?;
            if accepted < 0 || accepted as usize > used {
                return Ok(FAILED);
            }
            let (hits, rest) = probes[..used].split_at(accepted as usize);
            for hit in hits {
                self.cells[hit[0] as usize] = Cell::Inside;
            }
            if let Some(miss) = rest.first() {
                self.cells[miss[0] as usize] = Cell::Outside;
                exposed = true;
            }
        }
        Ok(if exposed && self.cells[center] == Cell::Inside {
            center as i32
        } else {
            SKIP
        })
    }
}

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.ShellCallbacks",
    name = "advance",
    descriptor = "(Ljava/lang/Object;[II)I"
)]
fn advance(
    java: &mut Java,
    cursor: &JObject<'_>,
    frame: &JObject<'_>,
    slot: i32,
) -> fabric::Result<i32> {
}

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.ShellCallbacks",
    name = "probe",
    descriptor = "(Ljava/lang/Object;[II)I"
)]
fn probe(
    java: &mut Java,
    cursor: &JObject<'_>,
    frame: &JObject<'_>,
    count: i32,
) -> fabric::Result<i32> {
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.ShellProbe")]
fn visit<'a>(
    java: &mut Java<'_, 'a>,
    cursor: JObject<'a>,
    frame: JObject<'a>,
    hollow: bool,
) -> fabric::Result<i32> {
    let frame = java.env.cast_local::<JIntArray>(frame)?;
    if frame.len(java.env)? != 28 {
        return Ok(FAILED);
    }
    let mut grid = if hollow {
        let mut bounds = [0; 6];
        frame.get_region(java.env, 0, &mut bounds)?;
        let Some(grid) = Grid::new(bounds) else {
            return Ok(FAILED);
        };
        frame.set_region(java.env, 0, &[grid.cells.len() as i32])?;
        Some(grid)
    } else {
        None
    };
    let mut slot = SKIP;
    let mut changed = 0i32;
    loop {
        // Apply the last accepted result before advancing the region iterator.
        // Bit 0 is the write result. Bit 1 indicates another position.
        let result = advance(java, &cursor, &frame, slot)?;
        if !(0..=3).contains(&result) {
            return Ok(FAILED);
        }
        changed = changed.wrapping_add(result & 1);
        if result & 2 == 0 {
            return Ok(changed);
        }
        let Some(grid) = &mut grid else {
            slot = SOLID;
            continue;
        };
        let mut point = [0; 3];
        frame.get_region(java.env, 0, &mut point)?;
        let [x, y, z] = point;
        slot = grid.material(Point::new(x, y, z), |rows| {
            frame.set_region(java.env, 0, rows.as_flattened())?;
            probe(java, &cursor, &frame, rows.len() as i32)
        })?;
        if slot == FAILED {
            return Ok(FAILED);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_at_first_miss_and_keep_unvisited_neighbors_unsampled() {
        let mut grid = Grid::new([0, 0, 0, 1, 2, 3]).unwrap();
        let first = grid
            .material(Point::ZERO, |points| {
                assert_eq!(points.len(), 7);
                assert_eq!(&points[1][1..], &[1, 0, 0]);
                assert_eq!(&points[2][1..], &[-1, 0, 0]);
                Ok(2)
            })
            .unwrap();
        assert!(first >= 0);
        assert_eq!(
            grid.material(Point::ZERO, |_| panic!("cached miss"))
                .unwrap(),
            first
        );
        assert_eq!(
            grid.material(-Point::EAST, |_| panic!("outside")).unwrap(),
            SKIP
        );
        assert_eq!(
            grid.cells.iter().filter(|&&c| c != Cell::Unknown).count(),
            3
        );
        assert!(
            grid.material(Point::EAST, |rows| {
                assert_eq!(&rows[0][1..], &[2, 0, 0]);
                Ok(0)
            })
            .unwrap()
                >= 0
        );
    }

    #[test]
    fn halo_indexing_keeps_distinct_axes_and_wraps_java_int_edges() {
        let x = i32::MAX;
        let y = i32::MIN;
        let mut grid = Grid::new([x - 1, y, -1, x, y + 1, 2]).unwrap();
        let edges = [
            (Point::new(x, y, 0), 2, 1, 2),
            (Point::new(x - 2, y, -2), 0, 1, 0),
            (Point::new(i32::MIN, i32::MAX, 3), 3, 0, 5),
        ];
        for (point, px, py, pz) in edges {
            assert_eq!(grid.index(point), Some((px * 6 + pz) * 4 + py));
        }
        let mut calls = 0;
        let outside = grid
            .material(Point::new(x, y, 0), |rows| {
                calls += 1;
                assert_eq!(rows[0], [57, x, y, 0]);
                Ok(0)
            })
            .unwrap();
        assert_eq!(outside, SKIP);
        assert_eq!(
            grid.material(Point::new(x - 1, y, 0), |rows| {
                calls += 1;
                // Its eastern neighbor was already outside.
                assert_eq!(rows, &[[33, x - 1, y, 0]]);
                Ok(1)
            })
            .unwrap(),
            33
        );
        assert_eq!(calls, 2);
    }

    #[test]
    fn batched_queries_agree_with_single_step_short_circuiting() {
        let mut grid = Grid::new([-1, 3, 0, 1, 4, 2]).unwrap();
        let mut expected = Vec::new();
        let mut visited = Vec::new();
        let inside = |[x, y, z]: [i32; 3]| y > 2 && x + z < 3 && (x, z) != (0, 1);
        let mut lookup = |position: Point| {
            let point = [position.x, position.y, position.z];
            if !expected.contains(&point) {
                expected.push(point);
            }
            inside(point)
        };
        for y in [4, 3, 4] {
            for x in (-1..=1).rev() {
                for z in 0..=2 {
                    let p = Point::new(x, y, z);
                    let selected = lookup(p) && shell::neighbors(p).into_iter().any(|q| !lookup(q));
                    let slot = grid
                        .material(p, |rows| {
                            for (n, &[_, x, y, z]) in rows.iter().enumerate() {
                                visited.push([x, y, z]);
                                if !inside([x, y, z]) {
                                    return Ok(n as i32);
                                }
                            }
                            Ok(rows.len() as i32)
                        })
                        .unwrap();
                    assert_eq!(
                        slot,
                        if selected {
                            grid.index(p).unwrap() as i32
                        } else {
                            SKIP
                        }
                    );
                }
            }
        }
        assert_eq!(expected, visited);
    }

    #[test]
    fn full_cell_and_bad_callback_do_not_issue_writes() {
        assert!(Grid::new([1, 0, 0, 0, 1, 1]).is_none());
        assert!(Grid::new([i32::MIN, 0, 0, i32::MAX, 1, 1]).is_none());
        assert!(Grid::new([0, 0, 0, 2048, 2048, 2048]).is_none());
        let mut grid = Grid::new([0, 0, 0, 2, 2, 2]).unwrap();
        assert_eq!(grid.material(Point::ZERO, |_| Ok(-1)).unwrap(), FAILED);
        assert_eq!(grid.material(Point::ZERO, |_| Ok(8)).unwrap(), FAILED);
        assert_eq!(grid.material(Point::ZERO, |_| Ok(7)).unwrap(), SKIP);
        assert_eq!(
            grid.material(Point::ZERO, |_| panic!("cached inside"))
                .unwrap(),
            SKIP
        );
    }
}
