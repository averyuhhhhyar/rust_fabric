//! World-space light bins built on the meshing thread. Shaders visit at most
//! four nearby sources even in caves containing thousands of luminous blocks.
use super::{Cells, Pos, Region};
use std::collections::BTreeMap;

const CELLS: usize = 10; // Five sections, two bins per section on each axis.
const EDGE: f32 = 8.;
const SLOTS: usize = 4;
const REACH: f32 = 12.;
const RADIUS: f32 = REACH + EDGE * 0.867;
const POINT: u32 = 0x30;
const SOLID: u32 = 3;

#[derive(Clone, Copy, Default)]
struct Source {
    center: [f32; 3],
    color: u32,
}

impl Source {
    fn packed(self) -> [u32; 4] {
        let [x, y, z] = self.center.map(f32::to_bits);
        [x, y, z, self.color]
    }
}

// Pick one light per 4 x 4 x 4 volume to limit the cost of building a
// cluster directly above lava. Prefer full blocks over small lights.
fn collect(cells: &Cells) -> Vec<Source> {
    let mut brightest = [Source::default(); 64];
    for (index, &value) in cells.iter().enumerate() {
        let raw = value >> 24;
        let intensity = match raw {
            SOLID => 15,
            POINT..=0x3f => raw & 15,
            _ => continue,
        };
        let x = index & 15;
        let y = index >> 8;
        let z = index >> 4 & 15;
        let slot = x / 4 + z / 4 * 4 + y / 4 * 16;
        let source = &mut brightest[slot];
        if intensity > (source.color >> 24 & 15) {
            let shape = if raw == SOLID { 16 } else { 0 };
            *source = Source {
                center: [x, y, z].map(|v| v as f32 + 0.5),
                color: (shape | intensity) << 24 | (value & 0xffffff),
            };
        }
    }
    brightest.into_iter().filter(|s| s.color != 0).collect()
}

#[derive(Default)]
pub(super) struct Sources {
    epoch: u64,
    sections: BTreeMap<Pos, Vec<Source>>,
}

#[derive(Default)]
pub(super) struct Grid {
    pub origin: Pos,
    pub entries: Vec<[u32; 4]>,
}

impl Sources {
    pub fn rebuild(&mut self, region: &Region) -> Grid {
        if self.epoch != region.epoch {
            self.epoch = region.epoch;
            self.sections.clear();
        }
        for at in &region.dirty {
            let lights = region.cells.get(at).map(|c| collect(c)).unwrap_or_default();
            if lights.is_empty() {
                self.sections.remove(at);
            } else {
                self.sections.insert(*at, lights);
            }
        }
        // Anchor all GPU positions relative to a nearby block, including
        // instances with negative coordinates at the far world border.
        let origin =
            std::array::from_fn(|i| region.cells.keys().map(|p| p[i]).min().unwrap_or(0) * 16);
        if self.sections.is_empty() {
            return Grid {
                origin,
                entries: vec![[0; 4]],
            };
        }
        let mut entries = vec![[0; 4]; CELLS.pow(3) * SLOTS];
        let mut score = vec![0.0; entries.len()];
        for (at, sources) in &self.sections {
            for &source in sources {
                let center =
                    std::array::from_fn(|i| (at[i] * 16 - origin[i]) as f32 + source.center[i]);
                let source = Source { center, ..source };
                let [xs, ys, zs] = center.map(|v| {
                    ((v - RADIUS) / EDGE).floor() as usize
                        ..(((v + RADIUS) / EDGE).ceil() as usize).min(CELLS)
                });
                for y in ys {
                    for z in zs.clone() {
                        for x in xs.clone() {
                            let bin = (x + CELLS * (z + CELLS * y)) * SLOTS;
                            let [u, v, w] = [x, y, z].map(|i| (i as f32 + 0.5) * EDGE);
                            let [a, b, c] = center;
                            let d2 = (u - a) * (u - a) + (v - b) * (v - b) + (w - c) * (w - c);
                            if d2 > RADIUS * RADIUS {
                                continue;
                            }
                            let importance = (source.color >> 24 & 15) as f32 / (1. + d2);
                            let mut weakest = bin;
                            for slot in bin + 1..bin + SLOTS {
                                if score[slot] < score[weakest] {
                                    weakest = slot;
                                }
                            }
                            if importance > score[weakest] {
                                score[weakest] = importance;
                                entries[weakest] = source.packed();
                            }
                        }
                    }
                }
            }
        }
        Grid { origin, entries }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn neighboring_sections_see_the_same_light_until_unload() {
        let mut sources = Sources::default();
        let mut area = Region::new();
        let mut cells = [0u32; 4096];
        cells[15] = 0x3e44ddaa;
        area.update([-1_874_999, -4, 0], Some(Arc::new(cells)));
        area.update([-1_874_998, -4, 0], Some(Arc::new([0x01405060; 4096])));
        let grid = sources.rebuild(&area.changes());
        assert_eq!(grid.origin, [-29_999_984, -64, 0]);
        let packed = grid.entries[2 * SLOTS];
        assert_eq!(packed[3], 0x0e44ddaa);
        assert_eq!(f32::from_bits(packed[0]), 15.5);
        assert_eq!(packed, grid.entries[SLOTS]);
        assert_eq!(grid.entries[8 * SLOTS], [0; 4]);
        area.update([-1_874_999, -4, 0], None);
        assert_eq!(sources.rebuild(&area.changes()).entries, [[0; 4]]);
    }

    #[test]
    fn interior_light_clusters_are_bounded_and_cleared_on_dimension_change() {
        let mut sources = Sources::default();
        let mut area = Region::new();
        area.update([0, 0, 0], Some(Arc::new([0x03ff8844; 4096])));
        let grid = sources.rebuild(&area.changes());
        assert_eq!(grid.entries.len(), 4 * 1000);
        assert!(grid.entries[..4].iter().all(|p| p[3] == 0x1fff8844));
        let replacement = Region {
            epoch: 1,
            ..Region::new()
        };
        assert_eq!(sources.rebuild(&replacement).entries, [[0; 4]]);
    }
}
