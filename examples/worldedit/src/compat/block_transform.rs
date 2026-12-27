// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Project a detached block's directional property domains in one call.
//! The clipboard's existing Rust palette path does not call this adapter.

use super::affine::Affine;
use crate::util::direction::{Direction, normalize};
use Direction::{Down, East, North, South, Up, West};

const FACES: [Direction; 6] = [North, East, South, West, Up, Down];
const COUNT: usize = Direction::ALL.len();

// A constrained property uses its own allowed order. Re-normalize the
// stored direction as WorldEdit does and give the last equal score priority.
fn nearest(vector: [f64; 3], allowed: impl Iterator<Item = Direction>) -> Option<Direction> {
    let [x, y, z] = normalize(vector);
    let mut best = None;
    let mut score = -2.;
    for direction in allowed {
        let [a, b, c] = normalize(direction.unit());
        let dot = a * x + b * y + c * z;
        if dot >= score {
            score = dot;
            best = Some(direction);
        }
    }
    best
}

fn ordinal(direction: Option<Direction>) -> i32 {
    direction.map_or(-1, |d| d as i32)
}

/// Third-party transforms may observe calls. Java invokes each callback in
/// the original order, passing its result and the transformed origin together.
#[fabric::java_export(class = "dev.rustfabric.worldedit.BlockTransforms", abi = "panama")]
fn closest(points: &[f64], domain: &[i32]) -> i32 {
    let &[x, y, z, a, b, c] = points else {
        return -1;
    };
    if domain.iter().any(|&i| i as usize >= COUNT) {
        return -1;
    }
    ordinal(nearest(
        [x - a, y - b, z - c],
        domain.iter().map(|&i| Direction::ALL[i as usize]),
    ))
}

// Layout shared with BlockTransformExtent. Four direct cardinal directions
// for connections and rails, six direct faces for orientation, three axes,
// sixteen rotation indices, then a complete row for each restricted property.
const PREFIX: usize = 4 + 6 + 3 + 16;
#[fabric::java_export(class = "dev.rustfabric.worldedit.BlockTransforms", abi = "panama")]
fn project(rows: &[f64], domains: &[i32], output: &mut [i32]) -> i32 {
    let Some(matrix) = Affine::read(rows) else {
        return -1;
    };
    if !domains.is_empty() && domains.last() != Some(&-1) {
        return -1;
    }
    if domains.iter().any(|&i| i != -1 && i as usize >= COUNT) {
        return -1;
    }
    let n = domains.iter().filter(|&&i| i == -1).count();
    if n.checked_mul(COUNT)
        .and_then(|size| PREFIX.checked_add(size))
        != Some(output.len())
    {
        return -1;
    }
    let points = Direction::ALL.map(|d| matrix.apply(d.unit()));
    let origin = matrix.apply([0.; 3]);
    let relative = points.map(|v| std::array::from_fn(|i| v[i] - origin[i]));
    let (prefix, choices) = output.split_at_mut(PREFIX);
    for d in FACES {
        let index = d as usize;
        if index < 4 {
            prefix[index] = ordinal(Direction::closest(points[index], false, |v| {
                FACES[..4].contains(&v)
            }));
        }
        prefix[4 + index] = ordinal(Direction::closest(points[index], true, |v| {
            FACES.contains(&v)
        }));
    }
    for (index, direction) in [East, Up, North].into_iter().enumerate() {
        prefix[10 + index] = ordinal(nearest(relative[direction as usize], FACES.into_iter()));
    }
    for d in Direction::ALL {
        if let Some(index) = d.rotation() {
            prefix[13 + usize::from(index)] = nearest(
                relative[d as usize],
                Direction::ALL
                    .into_iter()
                    .filter(|d| d.rotation().is_some()),
            )
            .and_then(Direction::rotation)
            .map_or(-1, i32::from);
        }
    }
    for (group, row) in domains
        .split_inclusive(|&i| i == -1)
        .zip(choices.as_chunks_mut::<COUNT>().0)
    {
        let allowed = &group[..group.len() - 1];
        for (value, point) in row.iter_mut().zip(relative) {
            *value = ordinal(nearest(
                point,
                allowed.iter().map(|&i| Direction::ALL[i as usize]),
            ));
        }
    }
    matrix.flags()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TURN: [f64; 12] = [0., 0., -1., 2., 0., 1., 0., -40., 1., 0., 0., 17.];

    #[test]
    fn domain_and_shape_validation_precedes_writes() {
        let mut out = [-8; PREFIX + COUNT];
        for domain in [&[][..], &[0][..], &[18, -1][..], &[-1, -1][..]] {
            assert_eq!(project(&TURN, domain, &mut out), -1);
            assert_eq!(out, [-8; PREFIX + COUNT]);
        }
    }

    #[test]
    fn translation_is_ignored_only_for_relative_properties() {
        let mut out = [-1; PREFIX + COUNT];
        assert_eq!(project(&TURN, &[0, 3, 2, 1, -1], &mut out), 0);
        assert_eq!(out[North as usize], South as i32);
        assert_eq!(out[PREFIX + North as usize], East as i32);
        assert_eq!(out[13], 4);
        assert_eq!(closest(&[1., 2., 0., 1., 0., 0.], &[0, 3, 2, 1]), 1);
        assert_eq!(closest(&[0.; 6], &[0, 1]), -1);
    }
}
