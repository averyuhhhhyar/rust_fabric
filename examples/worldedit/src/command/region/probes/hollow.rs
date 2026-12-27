// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! EditSession.hollowOutRegion. The command's all-at-once world snapshot
//! is not sufficient here: a foreign extent can observe *every* read,
//! even of an already visited cell. Preserve breadth-first read order.
use super::{Cell, Grid, JIntArray, JObject, Java, Point, shell};
use std::collections::VecDeque;

const BATCH: usize = 256;
type Row = [i32; 4];
type Read<'a> = dyn FnMut(&mut [Row], bool) -> fabric::Result<usize> + 'a;

fn seeds([x, y, z, a, b, c]: [i32; 6]) -> impl Iterator<Item = Point> {
    (x..=a)
        .flat_map(move |i| (y..=b).flat_map(move |j| [Point::new(i, j, z), Point::new(i, j, c)]))
        .chain((y..=b).flat_map(move |j| {
            (z..=c).flat_map(move |k| [Point::new(x, j, k), Point::new(a, j, k)])
        }))
        .chain((z..=c).flat_map(move |k| {
            (x..=a).flat_map(move |i| [Point::new(i, y, k), Point::new(i, b, k)])
        }))
}

fn expand(p: Point) -> [Point; 6] {
    // recurseDirections differs from the order used by RegionShape.
    [
        -Point::SOUTH,
        Point::EAST,
        Point::SOUTH,
        -Point::EAST,
        Point::UP,
        -Point::UP,
    ]
    .map(|d| p.wrapping_add(d))
}

struct Flood {
    grid: Grid,
    // Queue parent cells only; each is inserted at most once.
    frontier: VecDeque<Point>,
}

impl Flood {
    fn new(bounds: [i32; 6], thickness: i32) -> Option<Self> {
        let grid = Grid::bounded(bounds, 1 << 20)?;
        let layers = usize::try_from(thickness.saturating_sub(1)).unwrap_or(0);
        if layers > 65_536 || layers > (16 << 20) / grid.cells.len() {
            return None;
        }
        Some(Self {
            grid,
            frontier: VecDeque::new(),
        })
    }

    // Seeds stop at the first expansion and resume after draining its
    // entire queue. Within that queue, new work follows all pending reads.
    fn batch(
        &mut self,
        pending: &mut VecDeque<Point>,
        seed: bool,
        read: &mut Read<'_>,
    ) -> fabric::Result<bool> {
        let mut rows = [[0; 4]; BATCH];
        let mut size = 0;
        for (&p, row) in pending.iter().zip(&mut rows) {
            let Some(i) = self.grid.index(p) else {
                return Ok(false);
            };
            // Inside marks a pending sample. A duplicate must wait until
            // its first result determines whether to call Region.contains.
            if self.grid.cells[i] == Cell::Inside {
                break;
            }
            let known = self.grid.cells[i] == Cell::Outside;
            if !known {
                self.grid.cells[i] = Cell::Inside
            }
            *row = [i32::from(known), p.x, p.y, p.z];
            size += 1;
        }
        let count = read(&mut rows[..size], seed)?;
        if count == 0 || count > size {
            return Ok(false);
        }
        for (n, [status, x, y, z]) in rows[..size].iter().copied().enumerate() {
            let p = Point::new(x, y, z);
            let Some(i) = self.grid.index(p) else {
                return Ok(false);
            };
            if n < count {
                if pending.pop_front() != Some(p) || !(0..=2).contains(&status) {
                    return Ok(false);
                }
                if status == 2 {
                    if self.grid.cells[i] == Cell::Outside {
                        return Ok(false);
                    }
                    self.frontier.push_back(p);
                }
                if status != 0 {
                    self.grid.cells[i] = Cell::Outside;
                }
            }
            if self.grid.cells[i] == Cell::Inside {
                self.grid.cells[i] = Cell::Unknown;
            }
        }
        Ok(true)
    }

    fn scan(&mut self, bounds: [i32; 6], read: &mut Read<'_>) -> fabric::Result<bool> {
        let mut starts = seeds(bounds);
        let mut border = VecDeque::with_capacity(BATCH);
        let mut pending = VecDeque::with_capacity(BATCH + 6);
        loop {
            while pending.len() < BATCH {
                let Some(p) = self.frontier.pop_front() else {
                    break;
                };
                pending.extend(expand(p));
            }
            if pending.is_empty() {
                border.extend(starts.by_ref().take(BATCH - border.len()));
                if border.is_empty() {
                    return Ok(true);
                }
                if !self.batch(&mut border, true, read)? {
                    return Ok(false);
                }
            } else if !self.batch(&mut pending, false, read)? {
                return Ok(false);
            }
        }
    }

    fn protected(&self, p: Point) -> bool {
        shell::neighbors(p).into_iter().any(|q| {
            self.grid
                .index(q)
                .is_some_and(|i| self.grid.cells[i] == Cell::Outside)
        })
    }

    fn mark(&mut self, p: Point) -> bool {
        let Some(i) = self.grid.index(p) else {
            return false;
        };
        if self.grid.cells[i] == Cell::Unknown && self.protected(p) {
            self.grid.cells[i] = Cell::Inside;
        }
        true
    }

    fn merge(&mut self) {
        for cell in &mut self.grid.cells {
            if *cell == Cell::Inside {
                *cell = Cell::Outside;
            }
        }
    }

    fn mask(&self, [x, y, z, a, b, c]: [i32; 6]) -> Vec<u8> {
        let mut cells = Vec::with_capacity(self.grid.cells.len());
        for i in x..=a {
            for k in z..=c {
                for j in y..=b {
                    cells.push(u8::from(!self.protected(Point::new(i, j, k))));
                }
            }
        }
        cells
    }
}

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.HollowRegion",
    name = "read",
    descriptor = "(Ljava/lang/Object;[II)I"
)]
fn sample(
    java: &mut Java,
    cursor: &JObject<'_>,
    frame: &JObject<'_>,
    count: i32,
) -> fabric::Result<i32> {
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.ShellProbe")]
fn hollow<'a>(
    java: &mut Java<'_, 'a>,
    cursor: JObject<'a>,
    frame: JObject<'a>,
    thickness: i32,
) -> fabric::Result<JObject<'a>> {
    let frame = java.env.cast_local::<JIntArray>(frame)?;
    if frame.len(java.env)? != BATCH * 4 {
        return Ok(JObject::null());
    }
    let mut bounds = [0; 6];
    frame.get_region(java.env, 0, &mut bounds)?;
    let Some(mut flood) = Flood::new(bounds, thickness) else {
        return Ok(JObject::null());
    };
    if !flood.scan(bounds, &mut |rows, seeds| {
        frame.set_region(java.env, 0, rows.as_flattened())?;
        let count = rows.len() as i32;
        let read = sample(java, &cursor, &frame, if seeds { -count } else { count })?;
        frame.get_region(java.env, 0, rows.as_flattened_mut())?;
        Ok(read as usize)
    })? {
        return Ok(JObject::null());
    }
    let mut remaining = 16usize << 20;
    let mut points = [[0; 3]; BATCH];
    for _ in 1..thickness {
        loop {
            let n = sample(java, &cursor, &frame, 0)? as usize;
            if n > BATCH || n > remaining {
                return Ok(JObject::null());
            }
            remaining -= n;
            if n != 0 {
                frame.get_region(java.env, 0, points[..n].as_flattened_mut())?;
            }
            for &[x, y, z] in &points[..n] {
                if !flood.mark(Point::new(x, y, z)) {
                    return Ok(JObject::null());
                }
            }
            if n < BATCH {
                break;
            }
        }
        flood.merge();
    }
    Ok(java.env.byte_array_from_slice(&flood.mask(bounds))?.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn callbacks_preserve_duplicate_reads_and_boundary_membership() {
        let bounds = [0, 0, 0, 0, 0, 0];
        let mut flood = Flood::new(bounds, 1).unwrap();
        let mut reads = Vec::new();
        let mut callbacks = 0;
        let mut queried = 0;
        assert!(
            flood
                .scan(bounds, &mut |rows, seeds| {
                    callbacks += 1;
                    for (n, [status, x, y, z]) in rows.iter_mut().enumerate() {
                        let point = Point::new(*x, *y, *z);
                        reads.push(point);
                        if *status == 0 {
                            queried += 1;
                            *status = if point == Point::ZERO { 2 } else { 1 };
                        }
                        if seeds && *status == 2 {
                            return Ok(n + 1);
                        }
                    }
                    Ok(rows.len())
                })
                .unwrap()
        );
        assert_eq!(reads[0], Point::ZERO);
        assert_eq!(&reads[1..7], &expand(Point::ZERO));
        assert_eq!(&reads[7..], &[Point::ZERO; 5]);
        assert_eq!(queried, 7);
        assert!(callbacks < reads.len());
        assert_eq!(flood.mask(bounds), [0]);
    }

    #[test]
    fn dilation_reads_only_previous_layers() {
        let bounds = [-1, 0, 0, 2, 0, 0];
        let mut flood = Flood::new(bounds, 2).unwrap();
        assert!(
            flood
                .scan(bounds, &mut |rows, _| {
                    for [status, x, y, z] in rows.iter_mut() {
                        *status = if (*x, *y, *z) == (-1, 0, 0) { 1 } else { 0 };
                    }
                    Ok(rows.len())
                })
                .unwrap()
        );
        for x in -1..=2 {
            assert!(flood.mark(Point::new(x, 0, 0)))
        }
        assert_eq!(flood.mask(bounds), [1, 0, 1, 1]);
        flood.merge();
        assert_eq!(flood.mask(bounds), [0, 0, 0, 1]);
        assert!(Flood::new(bounds, i32::MAX).is_none());
        assert!(Flood::new([0, 0, 0, 512, 512, 512], 1).is_none());
        assert!(!flood.scan(bounds, &mut |_, _| Ok(0)).unwrap());
    }
}
