//! Greedy section-local quads. Transparent media keep their own entry/exit
//! faces so the integrator can follow rays through several blocks of glass.
use super::{Mesh, Pos, Region, Surface, offset};

const SOLID: u32 = 1;
const GLASS: u32 = 2;
const EMITTER: u32 = 3;
const WATER: u32 = 4;
const PANE: u32 = 0x10;
const FLUID: u32 = 0x20;
// The pane tag bit doubles as the always-present center post in the mask.
const POST: u32 = PANE;
const SIDE: [u32; 6] = [8, 2, 0, 0, 1, 4];
const A: f32 = 7. / 16.;
const B: f32 = 9. / 16.;

fn pane_parts(raw: u32) -> u32 {
    let shape = raw >> 24;
    if shape & 0xf0 == PANE { shape } else { 0 }
}

fn medium(value: u32) -> u32 {
    match value >> 24 {
        SOLID | EMITTER => SOLID,
        GLASS => GLASS,
        FLUID..=0x29 => WATER,
        _ => 0,
    }
}

impl Surface {
    pub(super) fn extract(region: &Region, at: Pos) -> Option<Self> {
        let cells = region.cells.get(&at)?;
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
                    let raw = cells[offset(cell)];
                    let here = medium(raw);
                    if here == 0 {
                        if face == 0 && pane_parts(raw) != 0 {
                            let neighbors = std::array::from_fn(|i| region.adjacent(at, cell, i));
                            surface.pane(cell, raw, neighbors);
                        }
                        continue;
                    }
                    let mut neighbor = cell;
                    neighbor[axis] += if face & 1 == 0 { -1 } else { 1 };
                    let adjacent = if (0..16).contains(&neighbor[axis]) {
                        cells[offset(neighbor)]
                    } else {
                        region.adjacent(at, cell, face)
                    };
                    let there = medium(adjacent);
                    if there == here || there == SOLID {
                        continue;
                    }
                    let pane = pane_parts(adjacent);
                    if here == GLASS && pane != 0 && (axis == 1 || pane & SIDE[face ^ 1] != 0) {
                        surface.glass_around_pane(cell, face, raw, pane);
                        continue;
                    }
                    if here == WATER {
                        // Side faces of partial cells are clipped to the waterline.
                        let above = region.adjacent(at, cell, 3);
                        let depth = if medium(above) == WATER {
                            1.0
                        } else {
                            ((raw >> 24) & 15) as f32 / 9.0
                        };
                        let material = WATER << 24 | (raw & 0xffffff);
                        if depth < 1. && face != 2 {
                            let lo = cell.map(|i| i as f32);
                            let mut hi = lo.map(|x| x + 1.);
                            hi[1] = lo[1] + depth;
                            surface.face(lo, hi, face, material);
                            continue;
                        }
                        *entry = material;
                    } else {
                        *entry = raw;
                    }
                }
                surface.plane(&mut plane, layer, face);
            }
        }
        (!surface.faces.is_empty()).then_some(surface)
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
            self.face(lo, hi, face, material);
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
                if side == 0 || side == piece {
                    let other = neighbors[face];
                    let overlap = if side == 0 { piece } else { SIDE[face ^ 1] };
                    if matches!(medium(other), SOLID | GLASS) || pane_parts(other) & overlap != 0 {
                        continue;
                    }
                }
                self.face(
                    [x + x0, y, z + z0],
                    [x + x1, y + 1., z + z1],
                    face,
                    material,
                );
            }
        }
    }

    fn glass_around_pane(&mut self, cell: Pos, face: usize, glass: u32, pane: u32) {
        let lo = cell.map(|v| v as f32);
        let hi = lo.map(|v| v + 1.);
        if face / 2 != 1 {
            // The connecting arm occupies the full height of the middle strip.
            let axis = 2 - face / 2;
            let mut end = hi;
            end[axis] = lo[axis] + A;
            self.face(lo, end, face, glass);
            let mut start = lo;
            start[axis] += B;
            self.face(start, hi, face, glass);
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
                        glass,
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
