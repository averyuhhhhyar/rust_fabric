// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Read-only scans in RegionVisitor order. Bound buffers to one transfer
//! window and skip cells outside an irregular selection.
use super::{Call, CuboidRegion, Error, Point, Result, Selection};
use crate::history::BATCH;
use fabric::server::blocks::StateId;

pub(in crate::command) fn states(
    call: &mut Call,
    selection: &Selection,
    mut visit: impl FnMut(&mut Call, Point, Option<StateId>) -> Result<()>,
) -> Result<()> {
    let bounds = selection.bounds;
    bounds.checked_len()?;
    let mut buffer = Vec::new();
    if selection.is_cuboid() {
        // Cuboid snapshots already use X/Z/Y order. Avoid materializing
        // coordinates or crossing the bridge for individual states.
        for tile in bounds.tiles() {
            let batch = CuboidRegion::new(tile.min.into(), tile.max.into());
            let len = tile
                .size()
                .ok_or_else(|| Error::message("Outside the world."))?;
            buffer.resize(len, -1);
            call.source.snapshot_into(tile, &mut buffer)?;
            for (at, &raw) in batch.points().zip(&buffer) {
                visit(call, at, StateId::from_raw(raw))?;
            }
        }
        Ok(())
    } else {
        windows(selection.points(), |coords| {
            buffer.resize(coords.len(), -1);
            call.source.snapshot_points_into(coords, &mut buffer)?;
            for (&[x, y, z], &raw) in coords.iter().zip(&buffer) {
                visit(call, Point::new(x, y, z), StateId::from_raw(raw))?;
            }
            Ok(())
        })
    }
}

fn windows(
    mut points: impl Iterator<Item = Point>,
    mut batch: impl FnMut(&[[i32; 3]]) -> Result<()>,
) -> Result<()> {
    let mut coords = Vec::new();
    loop {
        coords.clear();
        coords.extend(points.by_ref().take(BATCH).map(|p| [p.x, p.y, p.z]));
        if coords.is_empty() {
            return Ok(());
        }
        batch(&coords)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regions::{SelectionMode, Selector};

    #[test]
    fn sparse_reads_preserve_columns_across_transfer_boundaries() {
        let mut selector = Selector::default();
        selector.switch(SelectionMode::parse("poly").unwrap());
        selector.update(false, Point::new(3, -64, 4));
        selector.update(true, Point::new(23, 319, 4));
        selector.update(true, Point::new(3, 0, 24));
        let selection = selector.selection().unwrap();
        let mut expected = selection.points();
        let mut sizes = Vec::new();
        windows(selection.points(), |batch| {
            sizes.push(batch.len());
            for &[x, y, z] in batch {
                assert_eq!(expected.next(), Some(Point::new(x, y, z)));
                assert!(x + z <= 27);
            }
            Ok(())
        })
        .unwrap();
        assert_eq!(sizes, [BATCH, 231 * 384 - BATCH]);
        assert!(expected.next().is_none());
    }

    #[test]
    fn read_error_does_not_consume_another_window() {
        let mut visits = 0;
        let points = (0..2 * BATCH + 1).map(|x| {
            visits += 1;
            Point::new(x as i32, 0, 0)
        });
        let result = windows(points, |batch| {
            assert_eq!(batch.len(), BATCH);
            Err(Error::message("read failed"))
        });
        assert!(result.is_err());
        assert_eq!(visits, BATCH);
        windows(std::iter::empty(), |_| panic!("empty window")).unwrap();
    }
}
