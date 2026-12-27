// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{CELLS, CuboidRegion, Point, bounds};

/// The chunk list and the cell iterator are two independent plugin callbacks.
/// Verify their agreement before preparing any destination writes.
pub(super) struct Coverage {
    origin_x: i32,
    origin_z: i32,
    width: i32,
    depth: i32,
    targets: u16,
}

impl Coverage {
    pub(super) fn new(region: CuboidRegion) -> Option<Self> {
        let lo = region.min();
        let hi = region.max();
        let origin_x = lo.x >> 4;
        let origin_z = lo.z >> 4;
        let width = (hi.x >> 4) - origin_x + 1;
        let depth = (hi.z >> 4) - origin_z + 1;
        if width > 16 || depth > 16 || width * depth > 16 {
            return None;
        }
        Some(Self {
            origin_x,
            origin_z,
            width,
            depth,
            targets: 0,
        })
    }

    fn bit(&self, x: i32, z: i32) -> Option<u16> {
        let x = x.checked_sub(self.origin_x)?;
        let z = z.checked_sub(self.origin_z)?;
        if !(0..self.width).contains(&x) || !(0..self.depth).contains(&z) {
            return None;
        }
        Some(1 << (z * self.width + x))
    }

    pub(super) fn add(&mut self, x: i32, z: i32) -> Option<()> {
        let bit = self.bit(x, z)?;
        if self.targets & bit != 0 {
            return None;
        }
        self.targets |= bit;
        Some(())
    }

    pub(super) fn single(&self) -> bool {
        self.width == 1 && self.depth == 1
    }

    pub(super) fn complete(&self) -> bool {
        self.targets.count_ones() as i32 == self.width * self.depth
    }

    pub(super) fn covers(&self, point: Point) -> bool {
        self.bit(point.x >> 4, point.z >> 4)
            .is_some_and(|bit| self.targets & bit != 0)
    }
}

fn checked_request(request: &[i32]) -> Option<(CuboidRegion, Coverage)> {
    let &[x, y, z, width, height, depth, ref chunks @ ..] = request else {
        return None;
    };
    if width <= 0
        || !(1..=512).contains(&height)
        || depth <= 0
        || chunks.is_empty()
        || chunks.len() > 32
        || !chunks.len().is_multiple_of(2)
    {
        return None;
    }
    let min = Point::new(x, y, z);
    let max = Point::new(
        x.checked_add(width - 1)?,
        y.checked_add(height - 1)?,
        z.checked_add(depth - 1)?,
    );
    let region = CuboidRegion::new(min, max);
    bounds(region).ok()?;
    let mut coverage = Coverage::new(region)?;
    for &[cx, cz] in chunks.as_chunks::<2>().0 {
        coverage.add(cx, cz)?;
    }
    Some((region, coverage))
}

/// The generator can release a dependency once every request that could
/// still see it has completed. Target chunks must survive until encoding.
/// One-based first and last steps fit in two bytes. A zero skips a cell
/// outside every requested window. Only long, thin regions need this plan.
#[fabric::java_export(class = "dev.rustfabric.worldedit.TerrainRows", abi = "panama")]
fn windows(request: &[i32], border: i32, spans: &mut [i32]) -> i32 {
    if !(0..=10).contains(&border) {
        return 0;
    }
    let Some((_, coverage)) = checked_request(request) else {
        return 0;
    };
    let width = (coverage.width + 2 * border) as usize;
    let depth = (coverage.depth + 2 * border) as usize;
    if spans.len() != width * depth {
        return 0;
    }
    let targets = request[6..].as_chunks::<2>().0;
    let mut pending = vec![0_i32; spans.len()];
    for (step, &[x, z]) in targets.iter().enumerate() {
        let n = step as i32 + 1;
        let dx = (x - coverage.origin_x) as usize;
        let dz = (z - coverage.origin_z) as usize;
        let r = border as usize;
        for x in dx..=dx + 2 * r {
            for z in dz..=dz + 2 * r {
                let span = &mut pending[x * depth + z];
                if *span == 0 {
                    *span = n << 8;
                }
                let through = if x == dx + r && z == dz + r {
                    targets.len() as i32
                } else {
                    n
                };
                *span = (*span & !255) | (*span & 255).max(through);
            }
        }
    }
    let mut peak = 0;
    for step in 1..=targets.len() as i32 {
        let needed = pending
            .iter()
            .filter(|&&entry| (entry >> 8) <= step && step <= (entry & 255))
            .count() as i32;
        peak = peak.max(needed);
    }
    if peak > (2 * border + 5).pow(2) {
        return 0;
    }
    spans.copy_from_slice(&pending);
    peak
}

fn plan(request: &[i32], coordinates: &[i32]) -> Option<Vec<i32>> {
    if !coordinates.len().is_multiple_of(3) || coordinates.len() > 3 * CELLS {
        return None;
    }
    let (region, coverage) = checked_request(request)?;
    coordinates
        .as_chunks::<3>()
        .0
        .iter()
        .map(|&[x, y, z]| {
            let point = Point::new(x, y, z);
            if !coverage.covers(point) {
                return None;
            }
            i32::try_from(region.index(point)?).ok()
        })
        .collect()
}

/// Replace the prefix of the caller's scratch array with dense X/Z/Y offsets.
/// Repeated positions survive, even for a plugin's non-cuboid traversal.
#[fabric::java_export(class = "dev.rustfabric.worldedit.TerrainRows", abi = "panama")]
fn indexes(request: &[i32], coordinates: &mut [i32]) -> i32 {
    let Some(rows) = plan(request, coordinates) else {
        return -1;
    };
    coordinates[..rows.len()].copy_from_slice(&rows);
    rows.len() as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    fn strip(order: &[i32], north: bool) -> Vec<i32> {
        let mut request = if north {
            vec![0, 32, -112, 1, 1, 256]
        } else {
            vec![-112, 32, 0, 256, 1, 1]
        };
        for &x in order {
            request.extend(if north { [0, x] } else { [x, 0] });
        }
        request
    }

    #[test]
    fn long_strips_keep_targets_and_neighbors_across_retirement() {
        let mut order: Vec<i32> = (-7..=8).collect();
        for reverse in [false, true] {
            if reverse {
                order.reverse();
            }
            for north in [false, true] {
                let req = strip(&order, north);
                for border in 0..=10 {
                    let n = (16 + 2 * border) * (1 + 2 * border);
                    let mut spans = vec![0; n];
                    let peak = windows(&req, border as i32, &mut spans);
                    assert!(peak > 0 && peak <= (2 * border + 5).pow(2) as i32);
                    let mut measured = 0;
                    for (i, &x) in order.iter().enumerate() {
                        let step = i as i32 + 1;
                        let active = |&&span: &&i32| (span >> 8) <= step && (span & 255) >= step;
                        measured = measured.max(spans.iter().filter(active).count());
                        for dx in 0..=2 * border {
                            for dz in 0..=2 * border {
                                let col = (x + 7) as usize + dx;
                                let at = if north {
                                    dz * (16 + 2 * border) + col
                                } else {
                                    col * (1 + 2 * border) + dz
                                };
                                assert!(active(&&spans[at]));
                                if dx == border && dz == border {
                                    assert_eq!(spans[at] & 255, 16);
                                }
                            }
                        }
                    }
                    assert_eq!(measured, peak as usize);
                }
            }
        }
    }

    #[test]
    fn order_exceeding_dependency_budget_and_malformed_input_never_publish_a_prefix() {
        let mut spans = vec![-1; 34 * 19];
        let request = strip(&[-7, 8, -6, 7], false);
        assert_eq!(windows(&request, 9, &mut spans), 0);
        assert_eq!(windows(&request, 11, &mut spans), 0);
        assert_eq!(windows(&strip(&[-7, -7], false), 9, &mut spans), 0);
        assert_eq!(windows(&strip(&[-7, 8], false), 9, &mut spans[..20]), 0);
        assert!(spans.iter().all(|&entry| entry == -1));
        assert!(windows(&strip(&[-7, 8], false), 9, &mut spans) > 0);
        assert_eq!(spans[9 * 19 + 9], (1 << 8) | 2);
        assert_eq!(spans[24 * 19 + 9], (2 << 8) | 2);
    }

    #[test]
    fn non_cuboid_order_and_repeated_visits_span_eight_signed_chunks() {
        let request = [-16, 2, -1, 128, 2, 2, 6, 0, -1, -1];
        let mut points = [111, 3, 0, -16, 2, -1, 111, 3, 0, -15, 2, -1];
        assert_eq!(indexes(&request, &mut points), 4);
        assert_eq!(points[..4], [511, 0, 511, 1]);
    }

    #[test]
    fn malformed_layout_or_missing_chunk_never_publishes_a_prefix() {
        let request = [-1, -1, 0, 3, 1, 1, -1, 0];
        for input in [
            &[-1, -1, 0, 0, -1, 0][..],
            &[-1, 0, 0],
            &[-1, -1],
            &[i32::MIN, -1, 0],
        ] {
            let mut output = input.to_vec();
            assert_eq!(indexes(&request, &mut output), -1);
            assert_eq!(output, input);
        }
        for invalid in [
            &request[..5],
            &request[..6],
            &request[..7],
            &[-1, -1, 0, 3, 1, 1, -1, 0, -1, 0],
            &[0, 0, 0, 1, 1, 1, i32::MAX, 0],
            &[i32::MAX, 0, 0, 2, 1, 1, 0, 0],
            &[0, 0, 0, 128, 512, 33, 0, 0],
            &[0, 0, 0, 257, 1, 1, 0, 0],
            &[0, 0, 0, 0, 1, 1, 0, 0],
        ] {
            assert_eq!(indexes(invalid, &mut []), -1);
        }
    }
}
