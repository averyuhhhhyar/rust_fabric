//! Greedy section-local quads. Transparent media keep their own entry/exit
//! faces so the integrator can follow rays through several blocks of glass.
use super::{Mesh, Pos, Region, Surface, offset};

const SOLID: u32 = 1;
const GLASS: u32 = 2;
const EMITTER: u32 = 3;
const WATER: u32 = 4;
const PANE: u32 = 0x10;
const FLUID: u32 = 0x20;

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
                        if face == 0 && (raw >> 24) & 0xf0 == PANE {
                            surface.pane(cell, raw);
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

    fn pane(&mut self, cell: Pos, raw: u32) {
        let mask = (raw >> 24) & 15;
        let material = GLASS << 24 | (raw & 0xffffff);
        let (a, b) = (7. / 16., 9. / 16.);
        // Union of the center post and its four possible connections.
        // Omit all shared end caps to prevent false internal refraction.
        for (piece, bounds, open) in [
            (0, [a, a, b, b], mask),
            (1, [a, 0., b, a], 1 | 4),
            (2, [b, a, 1., b], 2 | 8),
            (4, [a, b, b, 1.], 1 | 4),
            (8, [0., a, a, b], 2 | 8),
        ] {
            if piece != 0 && mask & piece == 0 {
                continue;
            }
            let [x, y, z] = cell.map(|coord| coord as f32);
            let [x0, z0, x1, z1] = bounds;
            for (face, side) in [8, 2, 0, 0, 1, 4].into_iter().enumerate() {
                if open & side == 0 {
                    self.face(
                        [x + x0, y, z + z0],
                        [x + x1, y + 1., z + z1],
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
