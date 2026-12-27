// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Bulk clipboard records. The two BlockArrayClipboard implementations
//! have different strides. Only the bridge uses the JVM's X,Y,Z order.
mod metadata;

use crate::{
    extent::clipboard::{BlockArrayClipboard, ClipboardHolder},
    math::{BlockVector3 as Point, transform::Transform},
    regions::CuboidRegion,
};
use fabric::server::blocks::StateId;

const LIMIT: usize = 1 << 20;

#[derive(Clone, Copy)]
pub(super) struct Layout {
    region: CuboidRegion,
    origin: Point,
    width: usize,
    height: usize,
    depth: usize,
}

impl Layout {
    fn new(region: CuboidRegion, origin: Point) -> Option<Self> {
        let length = |a: i32, b: i32| (a.abs_diff(b) as usize).checked_add(1);
        let a = region.pos1;
        let b = region.pos2;
        let width = length(a.x, b.x)?;
        let height = length(a.y, b.y)?;
        let depth = length(a.z, b.z)?;
        if width.checked_mul(height)?.checked_mul(depth)? > LIMIT {
            return None;
        }
        Some(Self {
            region,
            origin,
            width,
            height,
            depth,
        })
    }

    pub(super) fn read(fields: &[i32]) -> Option<Self> {
        let &[x, y, z, a, b, c, i, j, k] = fields else {
            return None;
        };
        Self::new(
            CuboidRegion::new(Point::new(x, y, z), Point::new(a, b, c)),
            Point::new(i, j, k),
        )
    }

    pub(super) fn for_clip(holder: &ClipboardHolder) -> Option<Self> {
        let data = &holder.data;
        if !data.selection.is_cuboid()
            || !data.occupants.is_empty()
            || !data.stored.is_empty()
            || !holder.archive.is_empty()
        {
            return None;
        }
        let value = Self::new(data.selection.bounds, data.origin)?;
        (data.states.len() == value.len()).then_some(value)
    }

    pub(super) fn len(self) -> usize {
        self.width * self.height * self.depth
    }

    pub(super) fn header(self, fields: &mut [i32]) {
        let a = self.region.pos1;
        let b = self.region.pos2;
        let p = self.origin;
        fields.copy_from_slice(&[a.x, a.y, a.z, b.x, b.y, b.z, p.x, p.y, p.z]);
    }

    fn java_rows(self) -> impl Iterator<Item = std::ops::Range<usize>> {
        (0..self.height).flat_map(move |y| {
            (0..self.depth).map(move |z| {
                let start = (z * self.height + y) * self.width;
                start..start + self.width
            })
        })
    }

    pub(super) fn export(self, holder: &ClipboardHolder, ids: &mut [i32]) -> i32 {
        if ids.len() < self.len() {
            return -(self.len() as i32);
        }
        for (target, states) in self
            .java_rows()
            .zip(holder.data.states.chunks_exact(self.width))
        {
            for (to, from) in ids[target].iter_mut().zip(states) {
                *to = from.raw();
            }
        }
        self.len() as i32
    }

    pub(super) fn import(self, ids: &[i32], transform: Transform) -> Option<ClipboardHolder> {
        if ids.len() != self.len() {
            return None;
        }
        let mut states = Vec::with_capacity(self.len());
        for row in self.java_rows() {
            for &value in &ids[row] {
                states.push(StateId::from_raw(value)?);
            }
        }
        let mut holder = ClipboardHolder::from(BlockArrayClipboard {
            selection: self.region.into(),
            origin: self.origin,
            states,
            biomes: None,
            entities: Default::default(),
            occupants: Vec::new(),
            stored: Vec::new(),
        });
        holder.transform = transform;
        Some(holder)
    }
}

// Keep the affine transform lazy. The native clipboard has no independent
// translation component. Do not silently bake scales, shears or offsets.
pub(super) fn orientation(matrix: &[f64]) -> Option<Transform> {
    let &[a, b, c, 0., d, e, f, 0., g, h, i, 0.] = matrix else {
        return None;
    };
    let axes = [[a, b, c], [d, e, f], [g, h, i]];
    for row in axes {
        if !row.iter().all(|v| matches!(v.abs(), 0. | 1.))
            || row.iter().filter(|&&v| v != 0.).count() != 1
        {
            return None;
        }
    }
    for column in 0..3 {
        if axes.iter().filter(|row| row[column] != 0.).count() != 1 {
            return None;
        }
    }
    Some(Transform(axes))
}

pub(super) fn coefficients(transform: Transform, matrix: &mut [f64]) {
    for (row, [a, b, c]) in matrix.as_chunks_mut::<4>().0.iter_mut().zip(transform.0) {
        row.copy_from_slice(&[a, b, c, 0.]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unequal_axes_origin_capacity_and_read_only_aliases() {
        let fields = [6, 8, 10, 5, 6, 7, 1, 0, -1];
        let layout = Layout::read(&fields).unwrap();
        let ids: Vec<_> = (0..24).collect();
        let transform = Transform::default().rotate(90., 0., 0.);
        let clip = layout.import(&ids, transform).unwrap();
        assert_eq!(clip.data.origin, Point::new(1, 0, -1));
        for z in 0..4 {
            for y in 0..3 {
                for x in 0..2 {
                    assert_eq!(
                        clip.data
                            .block_at(Point::new(5 + x, 6 + y, 7 + z))
                            .unwrap()
                            .raw(),
                        x + y * 2 + z * 6
                    );
                }
            }
        }
        let mut short = [-7; 23];
        assert_eq!(layout.export(&clip, &mut short), -24);
        assert_eq!(short, [-7; 23]);
        let mut output = [-1; 25];
        assert_eq!(layout.export(&clip, &mut output), 24);
        assert_eq!(output[..24], ids);
        assert_eq!(output[24], -1);
        assert!(layout.import(&ids[..23], transform).is_none());
        assert!(layout.import(&[-1; 24], transform).is_none());
        let mut copy = clip.clone();
        std::sync::Arc::make_mut(&mut copy.archive).insert(0, vec![1].into());
        assert!(Layout::for_clip(&copy).is_none());
        assert!(Layout::for_clip(&clip).is_some());
        assert!(Layout::read(&[0, 0, 0, 1 << 20, 0, 0, 0, 0, 0]).is_none());
        assert!(Layout::read(&[i32::MIN, 0, 0, i32::MAX, 0, 0, 0, 0, 0]).is_none());
    }

    #[test]
    fn only_signed_axis_permutations_can_replace_a_transform() {
        let turn = Transform::default().rotate(0., 90., 180.);
        let mut matrix = [0.; 12];
        coefficients(turn, &mut matrix);
        assert_eq!(orientation(&matrix), Some(turn));
        matrix[3] = 2.;
        assert!(orientation(&matrix).is_none());
        matrix[3] = 0.;
        matrix[0] = f64::NAN;
        assert!(orientation(&matrix).is_none());
        assert!(orientation(&[1., 0., 0., 0., 1., 0., 0., 0., 0., 0., 1., 0.]).is_none());
        coefficients(turn.rotate(45., 0., 0.), &mut matrix);
        assert!(orientation(&matrix).is_none());
    }
}
