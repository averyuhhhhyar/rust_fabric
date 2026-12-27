// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! RegionShape visits blocks in region iterator order. Its pattern is
//! sampled *before* testing membership, once per distinct probe.
use crate::{
    Error, Result,
    math::BlockVector3 as Point,
    regions::{Selection, round::Kind},
};

pub(super) fn visit(
    shape: &Selection,
    walls: bool,
    mut sample: Option<impl FnMut(Point) -> f64>,
    mut write: impl FnMut(Point, f64) -> Result<()>,
) -> Result<()> {
    let bounds = shape.bounds;
    let len = bounds.checked_len()?;
    let (min, max) = (bounds.min(), bounds.max());
    // Valid draws are nonnegative. Avoid the padded 3-D Java allocation:
    // an exterior point past the bounding box has only one possible
    // adjacent cell inside it, so its draw can never be reused.
    let mut draws = Vec::new();
    if sample.is_some() {
        draws
            .try_reserve_exact(len)
            .map_err(|_| Error::message("Too many blocks in the operation."))?;
        draws.resize(len, -1.);
    }
    let mut draw = |point| {
        let Some(sample) = &mut sample else { return 0. };
        let Some(i) = bounds.index(point) else {
            return sample(point);
        };
        if draws[i] == -1. {
            draws[i] = sample(point);
        }
        draws[i]
    };
    let mut visit_point = |p: Point| -> Result<()> {
        if !shape.contains(p) {
            return Ok(());
        }
        let pick = draw(p);
        for offset in [
            Point::EAST,
            -Point::EAST,
            Point::SOUTH,
            -Point::SOUTH,
            Point::UP,
            -Point::UP,
        ] {
            let q = p.wrapping_add(offset);
            draw(q);
            // makeWalls extends only the top and bottom of the box.
            if walls && !(min.y..=max.y).contains(&q.y) {
                continue;
            }
            if !shape.contains(q) {
                return write(p, pick);
            }
        }
        Ok(())
    };

    let columns =
        shape.polygon_count().is_some() || shape.round.is_some_and(|s| s.kind == Kind::Cylinder);
    for z in min.z..=max.z {
        if columns {
            // FlatRegion3DIterator finishes each column before advancing X.
            for x in min.x..=max.x {
                for y in min.y..=max.y {
                    visit_point(Point::new(x, y, z))?;
                }
            }
        } else {
            for y in min.y..=max.y {
                for x in min.x..=max.x {
                    visit_point(Point::new(x, y, z))?;
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regions::{SelectionMode, Selector};

    fn column_shape() -> Selection {
        let mut s = Selector::default();
        s.switch(SelectionMode::Round(Kind::Cylinder));
        s.update(false, Point::new(31, 160, 32));
        s.update(true, Point::new(34, 162, 33));
        s.update(true, Point::new(29, 159, 34));
        s.selection().unwrap()
    }

    #[test]
    fn cache_and_visit_stop_at_first_failed_write() {
        let shape = column_shape();
        let mut reads = Vec::new();
        let mut writes = Vec::new();
        let result = visit(
            &shape,
            false,
            Some(|p| {
                reads.push(p);
                (reads.len() - 1) as f64
            }),
            |p, value| {
                writes.push((p, value as usize));
                if writes.len() == 2 {
                    return Err(Error::ChangeLimit(1));
                }
                Ok(())
            },
        );
        assert!(matches!(result, Err(Error::ChangeLimit(1))));
        let p = Point::new(29, 159, 30);
        assert_eq!(writes, [(p, 0), (p + Point::UP, 3)]);
        let q = p + Point::UP;
        assert_eq!(
            reads,
            [
                p,
                p + Point::EAST,
                p - Point::EAST,
                q,
                q + Point::EAST,
                q - Point::EAST
            ]
        );
    }

    #[test]
    fn wall_skips_flat_caps_but_retains_rim() {
        let shape = column_shape();
        let top = Point::new(31, 162, 32);
        let bottom = Point::new(31, 159, 32);
        for walls in [false, true] {
            let mut points = Vec::new();
            visit(&shape, walls, None::<fn(Point) -> f64>, |point, _| {
                points.push(point);
                Ok(())
            })
            .unwrap();
            assert_eq!(points.contains(&top), !walls);
            assert_eq!(points.contains(&bottom), !walls);
            assert!(points.contains(&Point::new(29, 159, 30)));
            assert!(!points.contains(&Point::new(31, 160, 32)));
        }
    }
}
