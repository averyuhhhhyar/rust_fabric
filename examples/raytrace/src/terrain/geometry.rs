//! Greedy section-local quads. Transparent media keep their own entry/exit
//! faces so the integrator can follow rays through several blocks of glass.
use super::{AXES, Mesh, Pos, Region, Surface, material, offset};

const SOLID: u32 = 1;
const GLASS: u32 = 2;
const EMITTER: u32 = 3;
const WATER: u32 = 4;
const DIM_EMITTER: u32 = 5;
const PANE: u32 = 0x10;
const FLUID: u32 = 0x20;
// Bit 31 marks water contact on glass and holds the high emission bit
// on dim lamps. The three normal bits below it are shared by all faces.
const WET: u32 = 1 << 31;
// The pane tag bit doubles as the always-present center post in the mask.
const POST: u32 = PANE;
const SIDE: [u32; 6] = [8, 2, 0, 0, 1, 4];
const A: f32 = 7. / 16.;
const B: f32 = 9. / 16.;

fn pane_parts(raw: u32) -> u32 {
    let shape = raw >> 24;
    if shape & 0xf0 == PANE { shape } else { 0 }
}

fn step(cell: Pos, face: usize) -> Pos {
    std::array::from_fn(|i| cell[i] + AXES[face][i])
}

fn water(raw: u32) -> u32 {
    WATER << 24 | (raw & 0xffffff)
}

// Keep full RGB and the three normal bits. A dim lamp stores the low
// three bits of its emission in tags 5..=12 and the high bit in bit 31.
// See lamp_power in rays.wgsl.
fn emitter(raw: u32) -> u32 {
    let level = raw >> 24 & 15;
    let tag = if level == 15 {
        EMITTER << 24
    } else {
        (DIM_EMITTER + (level & 7)) << 24 | (level >> 3) << 31
    };
    tag | (raw & 0xffffff)
}

fn medium(value: u32) -> u32 {
    match value >> 24 {
        SOLID => SOLID,
        GLASS => GLASS,
        FLUID..=0x29 => WATER,
        _ if material::cube_light(value) => SOLID,
        _ => 0,
    }
}

impl Surface {
    pub(super) fn extract(region: &Region, at: Pos) -> Option<Self> {
        let cells = region.cells.get(&at)?;
        let sample = |pos: Pos| {
            let value = if pos.iter().all(|v| (0..16).contains(v)) {
                cells[offset(pos)]
            } else {
                region.sample(at, pos)
            };
            material::surface(value)
        };
        let height = |cell, raw: u32| {
            if medium(sample(step(cell, 3))) == WATER {
                9
            } else {
                (raw >> 24) & 15
            }
        };
        let mut surface = Surface {
            mesh: Mesh {
                vertices: Vec::new(),
                triangles: Vec::new(),
            },
            faces: Vec::new(),
        };
        for face in 0..6 {
            let axis = face / 2;
            let u = (axis + 1) % 3;
            let v = (axis + 2) % 3;
            for layer in 0..16 {
                let mut plane = [0; 256];
                for (i, entry) in plane.iter_mut().enumerate() {
                    let mut cell = [0; 3];
                    cell[axis] = layer;
                    cell[u] = (i & 15) as i32;
                    cell[v] = (i >> 4) as i32;
                    let raw = material::surface(cells[offset(cell)]);
                    let here = medium(raw);
                    if here == 0 {
                        if face == 0 && pane_parts(raw) != 0 {
                            let neighbors = std::array::from_fn(|i| sample(step(cell, i)));
                            surface.pane(cell, raw, neighbors);
                        }
                        continue;
                    }
                    let neighbor = step(cell, face);
                    let adjacent = sample(neighbor);
                    let there = medium(adjacent);
                    let pane = pane_parts(adjacent);
                    if here == WATER {
                        if pane != 0 && (face == 2 || (face == 3 && height(cell, raw) == 9)) {
                            surface.around_pane(cell, face, water(raw), pane);
                            continue;
                        }
                        *entry = match face {
                            2 if there == 0 => water(raw),
                            // Retain the height until equal-height tops have merged.
                            3 if there == 0 || (there != WATER && height(cell, raw) < 9) => raw,
                            2 | 3 => 0,
                            _ if there == 0 || there == WATER => {
                                let bottom = if there == WATER {
                                    height(neighbor, adjacent)
                                } else {
                                    0
                                };
                                surface.strip(cell, face, water(raw), bottom, height(cell, raw))
                            }
                            _ => 0,
                        };
                        continue;
                    }
                    if there == here || there == SOLID {
                        continue;
                    }
                    if here == GLASS && pane != 0 && (axis == 1 || pane & SIDE[face ^ 1] != 0) {
                        surface.around_pane(cell, face, raw, pane);
                        continue;
                    }
                    if here == GLASS && there == WATER {
                        let depth = if face == 3 {
                            9
                        } else {
                            height(neighbor, adjacent)
                        };
                        *entry = match face {
                            2 if depth != 9 => raw, // Air gap below the glass.
                            _ if depth == 9 => raw | WET,
                            _ => {
                                surface.strip(cell, face, raw | WET, 0, depth);
                                surface.strip(cell, face, raw, depth, 9)
                            }
                        };
                    } else if material::cube_light(raw) {
                        *entry = emitter(raw);
                    } else {
                        *entry = raw;
                    }
                }
                surface.plane(&mut plane, layer, face);
            }
        }
        (!surface.faces.is_empty()).then_some(surface)
    }

    // Return full faces to the greedy mesher. Clip partial faces in ninths
    // of a block, including steps where two water levels meet.
    fn strip(&mut self, cell: Pos, face: usize, material: u32, bottom: u32, top: u32) -> u32 {
        if bottom >= top {
            return 0;
        }
        if bottom == 0 && top == 9 {
            return material;
        }
        let mut lo = cell.map(|v| v as f32);
        let mut hi = lo.map(|v| v + 1.);
        hi[1] = lo[1] + top as f32 / 9.;
        lo[1] += bottom as f32 / 9.;
        self.face(lo, hi, face, material);
        0
    }

    fn plane(&mut self, plane: &mut [u32; 256], layer: i32, face: usize) {
        let axis = face / 2;
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        for start in 0..256 {
            let material = plane[start];
            if material == 0 {
                continue;
            }
            let x = start % 16;
            let y = start / 16;
            let mut width = 1;
            while x + width < 16 && plane[start + width] == material {
                width += 1;
            }
            let mut height = 1;
            while y + height < 16 {
                let row = start + height * 16;
                if plane[row..row + width].iter().any(|&m| m != material) {
                    break;
                }
                height += 1;
            }
            for h in 0..height {
                let row = start + h * 16;
                plane[row..row + width].fill(0);
            }
            let mut lo = [0.; 3];
            lo[axis] = layer as f32;
            lo[u] = x as f32;
            lo[v] = y as f32;
            let mut hi = lo;
            hi[axis] += 1.;
            hi[u] += width as f32;
            hi[v] += height as f32;
            if face == 3 && medium(material) == WATER {
                hi[1] = lo[1] + ((material >> 24) & 15) as f32 / 9.;
                self.face(lo, hi, face, water(material));
            } else {
                self.face(lo, hi, face, material);
            }
        }
    }

    fn pane(&mut self, cell: Pos, raw: u32, neighbors: [u32; 6]) {
        let mask = pane_parts(raw);
        let material = GLASS << 24 | (raw & 0xffffff);
        // A pane is a union of a center post and up to four arms. A shared
        // cap would make a ray leave the glass while still inside the pane.
        for (piece, bounds, open) in [
            (POST, [A, A, B, B], mask),
            (1, [A, 0., B, A], 4),
            (2, [B, A, 1., B], 8),
            (4, [A, B, B, 1.], 1),
            (8, [0., A, A, B], 2),
        ] {
            if mask & piece == 0 {
                continue;
            }
            let [x, y, z] = cell.map(|coord| coord as f32);
            let [x0, z0, x1, z1] = bounds;
            for (face, side) in SIDE.into_iter().enumerate() {
                if open & side != 0 {
                    continue;
                }
                let mut cap = material;
                if side == 0 || side == piece {
                    let other = neighbors[face];
                    let overlap = if side == 0 { piece } else { SIDE[face ^ 1] };
                    if matches!(medium(other), SOLID | GLASS) || pane_parts(other) & overlap != 0 {
                        continue;
                    }
                    if medium(other) == WATER
                        && (face == 3 || (face == 2 && (other >> 24) & 15 == 9))
                    {
                        cap |= WET;
                    }
                }
                self.face([x + x0, y, z + z0], [x + x1, y + 1., z + z1], face, cap);
            }
        }
    }

    fn around_pane(&mut self, cell: Pos, face: usize, material: u32, pane: u32) {
        let lo = cell.map(|v| v as f32);
        let hi = lo.map(|v| v + 1.);
        if face / 2 != 1 {
            // The connecting arm occupies the full height of the middle strip.
            let axis = 2 - face / 2;
            let mut end = hi;
            end[axis] = lo[axis] + A;
            self.face(lo, end, face, material);
            let mut start = lo;
            start[axis] += B;
            self.face(start, hi, face, material);
            return;
        }
        let [x, y, z] = lo;
        let edges = [0., A, B, 1.];
        let parts = [[0, 1, 0], [8, POST, 2], [0, 4, 0]];
        for (row, cells) in parts.into_iter().enumerate() {
            for (column, part) in cells.into_iter().enumerate() {
                if pane & part == 0 {
                    self.face(
                        [x + edges[column], y, z + edges[row]],
                        [x + edges[column + 1], y + 1., z + edges[row + 1]],
                        face,
                        material,
                    );
                }
            }
        }
    }

    fn face(&mut self, lo: [f32; 3], hi: [f32; 3], face: usize, material: u32) {
        let axis = face / 2;
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        let mut a = lo;
        if face & 1 == 1 {
            a[axis] = hi[axis];
        }
        let mut b = a;
        let mut d = a;
        b[u] = hi[u];
        d[v] = hi[v];
        let mut c = b;
        c[v] = hi[v];
        if face & 1 == 0 {
            std::mem::swap(&mut b, &mut d);
        }
        let n = self.mesh.vertices.len() as u32;
        self.mesh.vertices.extend([a, b, c, d]);
        self.mesh
            .triangles
            .extend([[n, n + 1, n + 2], [n, n + 2, n + 3]]);
        self.faces.push(material | (face as u32) << 28);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn wet_glass(word: u32) -> bool {
        word & WET != 0 && word >> 24 & 15 == GLASS
    }

    fn area_on(surface: &Surface, axis: usize, plane: f32) -> f32 {
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        let (quads, tail) = surface.mesh.vertices.as_chunks::<4>();
        assert!(tail.is_empty());
        quads
            .iter()
            .filter(|quad| quad.iter().all(|p| p[axis] == plane))
            .map(|quad| ((quad[2][u] - quad[0][u]) * (quad[2][v] - quad[0][v])).abs())
            .sum()
    }

    #[test]
    fn lamp_faces_keep_all_levels_colors_and_normals() {
        for level in 1..=15 {
            let mut region = Region::new();
            let mut cells = [0; 4096];
            cells[0] = (0x50 | level) << 24 | 0xff8844;
            cells[1] = cells[0];
            cells[2] = 0x4eff8844; // A point source has no surface.
            region.update([0; 3], Some(Arc::new(cells)));
            let surface = Surface::extract(&region, [0; 3]).unwrap();
            assert_eq!(area_on(&surface, 0, 2.), 1.);
            assert_eq!(surface.faces.len(), 6);
            for (face, &word) in surface.faces.iter().enumerate() {
                assert_eq!(word >> 28 & 7, face as u32);
                assert_eq!(word & 0xffffff, 0xff8844);
                assert!(!wet_glass(word));
                let tag = word >> 24 & 15;
                if level == 15 {
                    assert_eq!(word, (face as u32) << 28 | 0x03ff8844);
                } else {
                    assert!((5..=12).contains(&tag));
                    assert_eq!((word >> 31) << 3 | (tag - 5), level);
                }
            }
        }
    }

    #[test]
    fn differently_lit_blocks_hide_their_shared_face_but_keep_distinct_shading() {
        let mut region = Region::new();
        let mut cells = [0; 4096];
        cells[0] = 0x53ff8844;
        cells[1] = 0x5fff8844;
        region.update([0; 3], Some(Arc::new(cells)));
        let surface = Surface::extract(&region, [0; 3]).unwrap();
        assert_eq!(area_on(&surface, 0, 1.), 0.);
        assert_eq!(surface.faces.len(), 10);
    }

    #[test]
    fn water_steps_close_the_exposed_strip_in_either_direction() {
        for (a, b) in [(8, 3), (3, 8), (1, 9), (8, 8)] {
            let mut region = Region::new();
            let mut cells = [0; 4096];
            cells[0] = (FLUID + a) << 24;
            cells[1] = (FLUID + b) << 24;
            region.update([0; 3], Some(Arc::new(cells)));
            let surface = Surface::extract(&region, [0; 3]).unwrap();
            let area = area_on(&surface, 0, 1.);
            assert!((area - a.abs_diff(b) as f32 / 9.).abs() < 1e-6);
            let tops = surface
                .faces
                .iter()
                .filter(|&&word| word >> 28 & 7 == 3)
                .count();
            assert_eq!(tops, if a == b { 1 } else { 2 });
        }
    }

    #[test]
    fn glass_owns_a_single_interface_split_at_the_waterline() {
        let mut region = Region::new();
        let mut cells = [0; 4096];
        cells[0] = 0x02e0fafa;
        cells[1] = 0x28ccddff;
        cells[3] = 0x58ff8844; // The lamp also uses bit 31 on its faces.
        region.update([0; 3], Some(Arc::new(cells)));
        let surface = Surface::extract(&region, [0; 3]).unwrap();
        assert_eq!(area_on(&surface, 0, 1.), 1.);
        let mut wet = surface
            .faces
            .iter()
            .enumerate()
            .filter(|(_, m)| wet_glass(**m));
        let (index, word) = wet.next().unwrap();
        assert_eq!(*word, WET | 1 << 28 | 0x02e0fafa);
        assert_eq!(surface.mesh.vertices[index * 4 + 2][1], 8. / 9.);
        assert!(wet.next().is_none());
    }

    #[test]
    fn water_above_a_neighbor_updates_the_diagonal_section_below() {
        let mut region = Region::new();
        let mut glass = [0; 4096];
        let mut water = [0; 4096];
        glass[offset([0, 15, 0])] = 0x02ffffff;
        water[offset([15, 15, 0])] = 0x28ccddff;
        region.update([0; 3], Some(Arc::new(glass)));
        region.update([-1, 0, 0], Some(Arc::new(water)));
        let lower = Surface::extract(&region, [0; 3]).unwrap();
        assert_eq!(lower.faces.len(), 7);
        region.changes();
        let mut above = [0; 4096];
        above[15] = 0x28ccddff;
        region.update([-1, 1, 0], Some(Arc::new(above)));
        assert!(region.dirty.contains(&[0; 3]));
        let full = Surface::extract(&region, [0; 3]).unwrap();
        assert_eq!(full.faces.len(), 6);
        assert!(full.faces.contains(&(WET | 0x02ffffff)));
    }

    #[test]
    fn water_under_glass_retains_the_air_gap() {
        for (depth, gap) in [(8, true), (9, false)] {
            let mut region = Region::new();
            let mut cells = [0; 4096];
            cells[0] = (FLUID + depth) << 24;
            cells[offset([0, 1, 0])] = 0x02ffffff;
            region.update([0; 3], Some(Arc::new(cells)));
            let surface = Surface::extract(&region, [0; 3]).unwrap();
            assert_eq!(area_on(&surface, 1, 1.), 1.);
            assert_eq!(area_on(&surface, 1, 8. / 9.) == 1., gap);
            assert_eq!(surface.faces.iter().copied().any(wet_glass), !gap);
        }
    }

    #[test]
    fn stacked_panes_share_only_overlapping_parts_across_sections() {
        let mut region = Region::new();
        let mut below = [0; 4096];
        let mut above = [0; 4096];
        below[offset([0, 15, 0])] = 0x13ffffff; // North and east
        above[0] = 0x15ffffff; // North and south
        region.update([0, -1, 0], Some(Arc::new(below)));
        region.update([0; 3], Some(Arc::new(above)));
        let lower = Surface::extract(&region, [0, -1, 0]).unwrap();
        let upper = Surface::extract(&region, [0; 3]).unwrap();
        // Only the east and south arms have exposed caps.
        let arm = (B - A) * A;
        assert_eq!(area_on(&lower, 1, 16.), arm);
        assert_eq!(area_on(&upper, 1, 0.), arm);
        region.update([0; 3], None);
        let lower = Surface::extract(&region, [0, -1, 0]).unwrap();
        assert_eq!(area_on(&lower, 1, 16.), 2. * arm + (B - A).powi(2));
    }

    #[test]
    fn horizontal_pane_ends_close_only_when_exposed() {
        for (adjacent, area) in [
            (0, B - A),
            (0x18ffffff, 0.),
            (0x02ffffff, 1. - (B - A)),
            (0x01ffffff, 1.),
        ] {
            let mut region = Region::new();
            let mut cells = [0; 4096];
            cells[0] = 0x12ffffff; // East
            cells[1] = adjacent;
            region.update([0; 3], Some(Arc::new(cells)));
            let surface = Surface::extract(&region, [0; 3]).unwrap();
            assert_eq!(area_on(&surface, 0, 1.), area, "{adjacent:#x}");
        }
    }

    #[test]
    fn glass_above_a_pane_leaves_its_footprint_open() {
        let mut region = Region::new();
        let mut cells = [0; 4096];
        cells[0] = 0x1fffffff;
        cells[offset([0, 1, 0])] = 0x02ffffff;
        region.update([0; 3], Some(Arc::new(cells)));
        let surface = Surface::extract(&region, [0; 3]).unwrap();
        assert_eq!(area_on(&surface, 1, 1.), 4. * A * A);
    }

    #[test]
    fn a_pane_touching_the_pool_bottom_has_one_wet_cap() {
        let mut region = Region::new();
        let mut cells = [0; 4096];
        cells[0] = 0x10e0fafa;
        cells[offset([0, 1, 0])] = 0x28ccddff;
        region.update([0; 3], Some(Arc::new(cells)));
        let surface = Surface::extract(&region, [0; 3]).unwrap();
        assert_eq!(area_on(&surface, 1, 1.), 1.);
        assert!(surface.faces.contains(&(WET | 0x32e0fafa)));
    }

    #[test]
    fn adjacent_sections_have_no_internal_walls() {
        let mut region = Region::new();
        region.update([0; 3], Some(Arc::new([0x01333333; 4096])));
        assert_eq!(Surface::extract(&region, [0; 3]).unwrap().faces.len(), 6);
        region.update([1, 0, 0], Some(Arc::new([0x01ffffff; 4096])));
        for pos in [[0; 3], [1, 0, 0]] {
            let surface = Surface::extract(&region, pos).unwrap();
            assert_eq!(surface.faces.len(), 5);
            assert_eq!(surface.mesh.triangles.len(), 10);
        }
    }

    #[test]
    fn glass_water_and_panes_have_distinct_geometry() {
        let mut region = Region::new();
        let mut cells = [0; 4096];
        cells[0] = 0x02eeeeee;
        cells[1] = 0x02eeeeee;
        cells[3] = 0x28ccddff;
        cells[5] = 0x10ffffff;
        region.update([0; 3], Some(Arc::new(cells)));
        let s = Surface::extract(&region, [0; 3]).unwrap();
        assert_eq!(s.faces.len(), 18);
        assert_eq!(
            s.faces.iter().filter(|m| (*m >> 24) & 15 == WATER).count(),
            6
        );
        assert!(s.mesh.vertices.iter().any(|p| p[1] == 8.0 / 9.0));
        assert!(s.mesh.vertices.iter().any(|p| p[0] == 5.0 + 7.0 / 16.0));
    }
}
