//! Greedy section-local quads. Transparent media keep their own entry/exit
//! faces so the integrator can follow rays through several blocks of glass.
use super::{AXES, Mesh, Pos, Region, Surface, material, offset};

const SOLID: u32 = 1;
const GLASS: u32 = 2;
const EMITTER: u32 = 3;
const WATER: u32 = 4;
const DIM_EMITTER: u32 = 5;
const LEAF: u32 = 13;
const FLUID: u32 = 0x20;
// Bit 31 marks water contact on glass and holds the high emission bit
// on dim lamps. The three normal bits below it are shared by all faces.
const WET: u32 = 1 << 31;
const POST: u32 = 0x10;
const SIDE: [u32; 6] = [8, 2, 0, 0, 1, 4];
const A: f32 = 7. / 16.;
const B: f32 = 9. / 16.;

// A top face touches any water above. The glass bottom remains dry if
// the water below ends before the shared plane.
fn contact(face: usize, depth: u32) -> u32 {
    match face {
        2 if depth < 9 => 0,
        3 if depth > 0 => 9,
        _ => depth,
    }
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
    fn empty() -> Self {
        Self {
            mesh: Mesh {
                vertices: Vec::new(),
                triangles: Vec::new(),
            },
            faces: Vec::new(),
        }
    }

    // A plane has one mask for each direction of travel. Keep the internal
    // layers of a canopy but share a single quad where two leaves touch.
    // At section seams the lower section owns the shared boundary.
    pub(super) fn leaves(region: &Region, at: Pos) -> Option<Self> {
        let cells = region.cells.get(&at)?;
        if !cells.iter().any(|&v| material::leaf_index(v) != 0) {
            return None;
        }
        let mut surface = Self::empty();
        for axis in 0..3 {
            let mut previous = [0; 256];
            for layer in 0..=16 {
                let mut plane = [0; 256];
                let mut occupied = false;
                for (i, entry) in plane.iter_mut().enumerate() {
                    let mut cell = [0; 3];
                    cell[axis] = layer;
                    cell[(axis + 1) % 3] = (i & 15) as i32;
                    cell[(axis + 2) % 3] = (i >> 4) as i32;
                    let lower = previous[i];
                    let mut upper = if layer == 16 {
                        0
                    } else {
                        material::leaf_index(cells[offset(cell)])
                    };
                    previous[i] = upper;
                    if lower == 0 && upper == 0 {
                        continue;
                    }
                    if layer == 0
                        && material::leaf_index(region.sample(at, step(cell, axis * 2))) != 0
                    {
                        continue;
                    }
                    if layer == 16 {
                        upper = material::leaf_index(region.sample(at, cell));
                    }
                    *entry = (LEAF << 24) | (lower << 12) | upper;
                    occupied = true;
                }
                if occupied {
                    surface.plane(&mut plane, layer, axis * 2);
                }
            }
        }
        (!surface.faces.is_empty()).then_some(surface)
    }

    pub(super) fn extract(region: &Region, at: Pos) -> Option<Self> {
        let cells = region.cells.get(&at)?;
        let sample = |pos: Pos| {
            if pos.iter().all(|v| (0..16).contains(v)) {
                cells[offset(pos)]
            } else {
                region.sample(at, pos)
            }
        };
        let height = |cell, raw: u32| {
            if medium(raw) != WATER {
                0
            } else if medium(material::surface(sample(step(cell, 3)))) == WATER {
                9
            } else {
                (raw >> 24) & 15
            }
        };
        let mut surface = Self::empty();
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
                    let value = cells[offset(cell)];
                    let raw = material::surface(value);
                    let here = medium(raw);
                    let own = material::pane(value);
                    if face == 0 && own != 0 {
                        let neighbors = std::array::from_fn(|i| {
                            let pos = step(cell, i);
                            let other = sample(pos);
                            (other, height(pos, material::surface(other)))
                        });
                        surface.pane(cell, value, neighbors, height(cell, raw));
                    }
                    if here == 0 {
                        continue;
                    }
                    let neighbor = step(cell, face);
                    let other = sample(neighbor);
                    let adjacent = material::surface(other);
                    let there = medium(adjacent);
                    // Leave room for glass on either side of the interface.
                    // Only the connecting arm can reach a vertical boundary.
                    let opposite = material::pane(other);
                    let pane = if axis == 1 {
                        own | opposite
                    } else {
                        (own & SIDE[face]) | (opposite & SIDE[face ^ 1])
                    };
                    if here == WATER {
                        let depth = height(cell, raw);
                        *entry = match face {
                            2 if there == 0 => surface.strip(cell, face, water(raw), 0, 9, pane),
                            3 if there == 0 || (there != WATER && depth < 9) => {
                                // A lower waterline only meets the pane in this cell.
                                let mask = if depth == 9 { pane } else { own };
                                if mask == 0 {
                                    raw // Merge equal-height tops in the greedy mesher.
                                } else {
                                    surface.strip(cell, face, water(raw), 0, depth, mask)
                                }
                            }
                            2 | 3 => 0,
                            _ if there == 0 || there == WATER => {
                                let bottom = height(neighbor, adjacent);
                                surface.strip(cell, face, water(raw), bottom, depth, pane)
                            }
                            _ => 0,
                        };
                        continue;
                    }
                    if there == here || there == SOLID {
                        continue;
                    }
                    if here == GLASS {
                        let depth = contact(face, height(neighbor, adjacent));
                        *entry = match depth {
                            0 => surface.strip(cell, face, raw, 0, 9, pane),
                            9 => surface.strip(cell, face, raw | WET, 0, 9, pane),
                            _ => {
                                surface.strip(cell, face, raw | WET, 0, depth, pane);
                                surface.strip(cell, face, raw, depth, 9, pane)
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
    fn strip(
        &mut self,
        cell: Pos,
        face: usize,
        material: u32,
        bottom: u32,
        top: u32,
        pane: u32,
    ) -> u32 {
        if bottom >= top {
            return 0;
        }
        if bottom == 0 && top == 9 && pane == 0 {
            return material;
        }
        let mut lo = cell.map(|v| v as f32);
        let mut hi = lo.map(|v| v + 1.);
        hi[1] = lo[1] + top as f32 / 9.;
        lo[1] += bottom as f32 / 9.;
        if pane == 0 {
            self.face(lo, hi, face, material);
        } else {
            self.around_pane(lo, hi, face, material, pane);
        }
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

    fn pane(&mut self, cell: Pos, raw: u32, neighbors: [(u32, u32); 6], own_depth: u32) {
        let mask = material::pane(raw);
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
                let depth = if side == 0 || side == piece {
                    let (other, depth) = neighbors[face];
                    let overlap = if side == 0 { piece } else { SIDE[face ^ 1] };
                    if matches!(medium(material::surface(other)), SOLID | GLASS)
                        || material::pane(other) & overlap != 0
                    {
                        continue;
                    }
                    contact(face, depth)
                } else {
                    own_depth
                };
                let waterline = y + depth as f32 / 9.;
                if depth > 0 {
                    self.face(
                        [x + x0, y, z + z0],
                        [x + x1, waterline, z + z1],
                        face,
                        material | WET,
                    );
                }
                if depth < 9 {
                    self.face(
                        [x + x0, waterline, z + z0],
                        [x + x1, y + 1., z + z1],
                        face,
                        material,
                    );
                }
            }
        }
    }

    fn around_pane(&mut self, lo: [f32; 3], hi: [f32; 3], face: usize, material: u32, pane: u32) {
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
                        [x + edges[column + 1], hi[1], z + edges[row + 1]],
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

    fn pane(connections: u8, water_height: u8) -> u32 {
        material::classify(fabric::client::sections::BlockInfo {
            state_id: 0,
            key: "minecraft:blue_stained_glass_pane",
            air: false,
            solid_render: false,
            has_block_entity: false,
            map_color: 0,
            glass_color: Some(0x3456ab),
            connections,
            emission: 0,
            water_height,
        })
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
    fn canopy_faces_merge_per_plane_without_rasterizing_each_texel() {
        let mut region = Region::new();
        region.update([0; 3], Some(Arc::new([material::leaf(1, 0); 4096])));
        assert!(Surface::extract(&region, [0; 3]).is_none());
        let leaves = Surface::leaves(&region, [0; 3]).unwrap();
        assert_eq!(leaves.faces.len(), 51);
        assert_eq!(leaves.mesh.triangles.len(), 102);
        for axis in 0..3 {
            for layer in 0..=16 {
                let upper = u32::from(layer != 16);
                let lower = u32::from(layer != 0);
                let tag = (axis as u32) << 29 | LEAF << 24 | (lower << 12) | upper;
                assert_eq!(leaves.faces[axis * 17 + layer], tag);
                assert_eq!(area_on(&leaves, axis, layer as f32), 256.);
            }
        }
    }

    #[test]
    fn leaf_seams_keep_both_entering_faces_and_close_after_unload() {
        for axis in 0..3 {
            let mut region = Region::new();
            let lower = AXES[2 * axis];
            region.update(lower, Some(Arc::new([material::leaf(4095, 0); 4096])));
            region.update([0; 3], Some(Arc::new([material::leaf(2, 0); 4096])));
            let a = Surface::leaves(&region, lower).unwrap();
            let b = Surface::leaves(&region, [0; 3]).unwrap();
            assert_eq!(a.faces.len() + b.faces.len(), 101);
            assert_eq!(area_on(&a, axis, 16.), 256.);
            assert_eq!(area_on(&b, axis, 0.), 0.);
            assert_eq!(a.faces[axis * 17 + 16] & 0xffffff, (4095 << 12) | 2);
            let _ = region.changes();
            region.update(lower, None);
            assert!(region.dirty.contains(&[0; 3]));
            let b = Surface::leaves(&region, [0; 3]).unwrap();
            assert_eq!(area_on(&b, axis, 0.), 256.);
            assert_eq!(b.faces[axis * 17] & 0xffffff, 2);
        }
    }

    #[test]
    fn waterlogged_leaves_keep_the_fluid_geometry_and_never_glow() {
        let mut region = Region::new();
        let mut cells = [0; 4096];
        cells[0] = material::leaf(201, 7);
        assert!(material::lamp(cells[0]).is_none());
        assert_eq!(material::pane(cells[0]), 0);
        region.update([0; 3], Some(Arc::new(cells)));
        let leaves = Surface::leaves(&region, [0; 3]).unwrap();
        let water = Surface::extract(&region, [0; 3]).unwrap();
        assert_eq!(leaves.faces.len(), 6);
        assert_eq!(water.faces.len(), 6);
        assert_eq!(area_on(&water, 1, 7. / 9.), 1.);
        assert!(water.faces.iter().all(|v| v >> 24 & 15 == WATER));
        region.update([0; 3], Some(Arc::new([0x0100ff00; 4096])));
        assert!(Surface::leaves(&region, [0; 3]).is_none());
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
    fn waterlogged_panes_keep_their_connections_tint_and_waterline() {
        for mask in 0..16 {
            for depth in 1..=9 {
                let value = pane(mask, depth);
                assert_eq!(material::pane(value), POST | u32::from(mask));
                assert_eq!(value & 0xffffff, 0x3456ab);
                assert_eq!(material::surface(value) >> 24, FLUID | u32::from(depth));
                assert_eq!(material::lamp(value), None);
                assert!(!material::cube_light(value));
            }
        }
        let mut region = Region::new();
        let mut cells = [0; 4096];
        cells[0] = pane(2, 8);
        cells[1] = 0x02ffffff;
        region.update([0; 3], Some(Arc::new(cells)));
        let surface = Surface::extract(&region, [0; 3]).unwrap();
        assert_eq!(area_on(&surface, 0, 1.), 1. - (B - A));
        assert_eq!(area_on(&surface, 1, 8. / 9.), 1. - (B - A) * B);
        assert!(surface.faces.contains(&(WET | 0x023456ab)));
        assert!(surface.faces.contains(&0x023456ab));
    }

    #[test]
    fn stacked_waterlogged_panes_only_expose_unmatched_glass_caps() {
        let mut region = Region::new();
        let mut below = [0; 4096];
        let mut above = [0; 4096];
        below[offset([0, 15, 0])] = pane(3, 8);
        above[0] = pane(5, 8);
        region.update([0, -1, 0], Some(Arc::new(below)));
        region.update([0; 3], Some(Arc::new(above)));
        for (at, y, face) in [([0, -1, 0], 16., 3), ([0; 3], 0., 2)] {
            let surface = Surface::extract(&region, at).unwrap();
            assert_eq!(area_on(&surface, 1, y), (B - A) * A);
            assert!(surface.faces.contains(&(WET | face << 28 | 0x023456ab)));
        }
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
