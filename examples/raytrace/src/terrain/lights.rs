//! World-space light bins built on the meshing thread. Shaders visit at most
//! four nearby sources even in caves containing thousands of luminous blocks.
use super::{Cells, Pos, Region, material};
use std::collections::BTreeMap;

const CELLS: usize = 10; // Five sections, two bins per section on each axis.
const EDGE: f32 = 8.;
const SLOTS: usize = 4;
const REACH: f32 = 12.;
const RADIUS: f32 = REACH + EDGE * 0.867;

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

fn priority(value: u32) -> (u32, bool) {
    (value >> 24 & 15, value & material::CUBE != 0)
}

// Pick one light per 4 x 4 x 4 volume to limit the cost of building a
// cluster directly above lava. Prefer full blocks at equal intensity.
fn collect(cells: &Cells) -> Vec<Source> {
    let mut brightest = [Source::default(); 64];
    for (index, &value) in cells.iter().enumerate() {
        let Some(color) = material::lamp(value) else {
            continue;
        };
        let x = index & 15;
        let y = index >> 8;
        let z = index >> 4 & 15;
        let slot = x / 4 + z / 4 * 4 + y / 4 * 16;
        let source = &mut brightest[slot];
        if priority(color) > priority(source.color) {
            *source = Source {
                center: [x, y, z].map(|v| v as f32 + 0.5),
                color,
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
    use fabric::client::sections::BlockInfo;
    use std::sync::Arc;

    fn block(key: &str, emission: u8, solid_render: bool, water_height: u8) -> u32 {
        material::classify(BlockInfo {
            state_id: 0,
            key,
            air: false,
            solid_render,
            has_block_entity: false,
            map_color: 0,
            glass_color: None,
            connections: 0,
            emission,
            water_height,
        })
    }

    fn lamp(emission: u8, solid_render: bool) -> u32 {
        block("test:lamp", emission, solid_render, 0)
    }

    #[test]
    fn lamps_keep_the_block_emission_and_shadow_shape() {
        let mut cells = [0; 4096];
        for solid in [false, true] {
            cells[0] = lamp(0, solid);
            assert!(collect(&cells).is_empty());
            for level in 1..=15 {
                cells[0] = lamp(level, solid);
                let sources = collect(&cells);
                assert_eq!(sources.len(), 1);
                let packed = u32::from(solid) << 28 | u32::from(level) << 24 | 0xffad57;
                assert_eq!(sources[0].color, packed);
            }
        }
    }

    #[test]
    fn cluster_prefers_the_brightest_lamp_then_the_solid_block() {
        let mut cells = [0; 4096];
        for (cube, point) in [(0, 1), (1, 0)] {
            cells[cube] = lamp(3, true);
            cells[point] = lamp(14, false);
            assert_eq!(collect(&cells)[0].color, 0x0effad57);
            cells[cube] = lamp(14, true);
            assert_eq!(collect(&cells)[0].color, 0x1effad57);
        }
    }

    #[test]
    fn waterlogged_lamps_keep_the_water_mesh_and_their_own_light() {
        use super::super::Surface;
        let mut area = Region::new();
        let mut sources = Sources::default();
        let water = block("minecraft:water", 0, false, 8);
        let mut cells = [0; 4096];
        cells[0] = block("minecraft:glass", 0, false, 0);
        cells[1] = water;
        cells[2] = water;
        area.update([0; 3], Some(Arc::new(cells)));
        let plain = Surface::extract(&area, [0; 3]).unwrap();
        for (key, level, expected) in [
            ("minecraft:soul_lantern", 10, 0x0a48d9ff),
            ("minecraft:sea_pickle", 6, 0x06ffad57),
            ("minecraft:water", 0, 0),
        ] {
            cells[1] = block(key, level, false, 8);
            area.update([0; 3], Some(Arc::new(cells)));
            let grid = sources.rebuild(&area.changes());
            assert_eq!(grid.entries[0][3], expected);
            let surface = Surface::extract(&area, [0; 3]).unwrap();
            assert_eq!(surface.mesh.vertices, plain.mesh.vertices);
            assert_eq!(surface.faces, plain.faces);
        }
    }

    #[test]
    fn neighboring_sections_see_the_same_light_until_unload() {
        let mut sources = Sources::default();
        let mut area = Region::new();
        let mut cells = [0u32; 4096];
        cells[15] = 0x4e44ddaa;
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
        area.update([0, 0, 0], Some(Arc::new([0x5fff8844; 4096])));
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
