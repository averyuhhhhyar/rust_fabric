//! Indexed unit meshes. Both spheres share a single bottom-level structure.
use std::f32::consts::{PI, TAU};

pub struct Mesh {
    pub vertices: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

impl Mesh {
    pub fn ground() -> Self {
        // Extends beyond the shader's far plane in every direction.
        Self {
            vertices: vec![
                [-128., 0., -128.],
                [-128., 0., 128.],
                [128., 0., 128.],
                [128., 0., -128.],
            ],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
        }
    }

    pub fn sphere() -> Self {
        const RINGS: u32 = 192;
        const SIDES: u32 = RINGS * 2;
        let mut vertices = Vec::with_capacity((2 + SIDES * (RINGS - 1)) as usize);
        let mut triangles = Vec::with_capacity((2 * SIDES * (RINGS - 1)) as usize);
        vertices.push([0., 1., 0.]);
        for ring in 1..RINGS {
            let (r, y) = (PI * ring as f32 / RINGS as f32).sin_cos();
            for side in 0..SIDES {
                let (z, x) = (TAU * side as f32 / SIDES as f32).sin_cos();
                vertices.push([r * x, y, r * z]);
            }
        }
        let south = vertices.len() as u32;
        vertices.push([0., -1., 0.]);
        for side in 0..SIDES {
            let next = (side + 1) % SIDES;
            let mut a = 1 + side;
            let mut b = 1 + next;
            triangles.push([0, b, a]);
            for _ in 1..RINGS - 1 {
                triangles.push([a, b, a + SIDES]);
                triangles.push([a + SIDES, b, b + SIDES]);
                a += SIDES;
                b += SIDES;
            }
            triangles.push([a, b, south]);
        }
        Self {
            vertices,
            triangles,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sphere_is_closed_and_has_no_degenerate_faces() {
        use std::collections::HashSet;
        let mesh = Mesh::sphere();
        let mut directed = HashSet::new();
        for [a, b, c] in mesh.triangles {
            for edge in [(a, b), (b, c), (c, a)] {
                assert!(directed.insert(edge));
            }
            let [a, b, c] = [a, b, c].map(|i| mesh.vertices[i as usize]);
            let volume = a[0] * (b[1] * c[2] - b[2] * c[1])
                + a[1] * (b[2] * c[0] - b[0] * c[2])
                + a[2] * (b[0] * c[1] - b[1] * c[0]);
            assert!(volume > 0.0);
        }
        assert!(directed.iter().all(|&(a, b)| directed.contains(&(b, a))));
    }
}
