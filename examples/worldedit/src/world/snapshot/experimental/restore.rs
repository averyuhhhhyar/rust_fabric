// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! SnapshotRestore. Group a selection into chunk intersections before I/O
//! and commit edits through the ordinary masked, undoable edit session.
mod groups;
mod order;
use super::fs::Snapshot;
use crate::{
    Error, Result,
    edit_session::{Destination, EditSession},
    function::split_state,
    math::BlockVector3 as Point,
    regions::{CuboidRegion, Selection},
    world::chunk::anvil_chunk_18::{Chunk, Compound},
};
use fabric::server::blocks::StateId;
use fastnbt::Value;
use groups::Groups;

/// JVM regions may be sparse or repeat the same position. Keep their Java
/// references on the caller thread and return only the encounter-order links.
#[fabric::java_export(class = "dev.rustfabric.worldedit.RestoreOrder", abi = "panama")]
fn plan(rows: &mut [i32]) -> i32 {
    order::link(rows).unwrap_or(-1)
}

#[derive(Default)]
pub(crate) struct Restore {
    pub loaded: usize,
    pub missing: usize,
    pub errors: usize,
    pub last_error: Option<String>,
}

fn columns(region: CuboidRegion) -> impl Iterator<Item = (i32, i32, CuboidRegion)> {
    let (min, max) = (region.min(), region.max());
    (min.x >> 4..=max.x >> 4).flat_map(move |x| {
        (min.z >> 4..=max.z >> 4).map(move |z| {
            let first = Point::new(x << 4, min.y, z << 4);
            let last = Point::new(first.x | 15, max.y, first.z | 15);
            (x, z, CuboidRegion::new(first.max(min), last.min(max)))
        })
    })
}

fn resolve(session: &mut EditSession, name: &str, properties: &Compound) -> Result<StateId> {
    if name.contains(['[', ']', '{', '}']) {
        return Err(Error::message("Invalid block identifier."));
    }
    let (source, registry) = session.registry();
    let id = registry.state(source, name, "[snapshot]")?;
    if properties.is_empty() {
        return Ok(id);
    }
    let full = &registry.info(source, id)?.name;
    let (block, defaults) = split_state(full);
    let mut updated = block.to_owned();
    // Stock applies only declared state properties and ignores stale ones.
    for property in defaults.split(',') {
        let Some((key, _)) = property.split_once('=') else {
            continue;
        };
        if let Some(Value::String(value)) = properties.get(key) {
            if value.contains([',', '[', ']', '=']) {
                return Err(Error::message("Invalid property value."));
            }
            updated.push(if updated.len() == block.len() {
                '['
            } else {
                ','
            });
            updated.push_str(key);
            updated.push('=');
            updated.push_str(value);
        }
    }
    if updated.len() == block.len() {
        return Ok(id);
    }
    updated.push(']');
    registry.state(source, &updated, "[snapshot]")
}

/// SnapshotRestore has a dedicated X/Y/Z traversal for cuboids.
/// Other selectors use their ordinary WorldEdit region iterator.
fn cuboid_points(region: CuboidRegion) -> impl Iterator<Item = Point> {
    let (a, b) = (region.min(), region.max());
    (a.x..=b.x).flat_map(move |x| {
        (a.y..=b.y).flat_map(move |y| (a.z..=b.z).map(move |z| Point::new(x, y, z)))
    })
}

impl Restore {
    fn read_chunk(
        &mut self,
        session: &mut EditSession,
        snapshot: &mut Snapshot,
        x: i32,
        z: i32,
    ) -> Result<Option<Chunk>> {
        match Chunk::read(snapshot, x, z, |name, props| resolve(session, name, props)) {
            Ok(Some(chunk)) => {
                self.loaded += 1;
                Ok(Some(chunk))
            }
            Ok(None) => {
                self.missing += 1;
                Ok(None)
            }
            Err(Error::User(message)) => {
                self.errors += 1;
                self.last_error = Some(message);
                Ok(None)
            }
            Err(err) => {
                // A fatal later read must not discard an accepted prefix.
                session.flush()?;
                Err(err)
            }
        }
    }

    pub(crate) fn apply(
        &mut self,
        session: &mut EditSession,
        selection: Selection,
        snapshot: &mut Snapshot,
    ) -> Result<()> {
        let region = selection.bounds;
        region.checked_len()?;
        let (source, registry) = session.registry();
        let air = registry.state(source, "minecraft:air", "[snapshot]")?;
        let mask = session.destination();
        if selection.is_cuboid() && mask == Destination::Any {
            // Without exclusions first encounter is always X then Z.
            // Stream one chunk at a time without allocating any links.
            for (x, z, column) in columns(region) {
                if let Some(chunk) = self.read_chunk(session, snapshot, x, z)? {
                    for p in cuboid_points(column) {
                        let (state, tag) = chunk.at(p, air);
                        session.set_full(p, state, None, tag)?;
                    }
                }
            }
            return Ok(());
        }
        let before = (mask == Destination::Buffered).then_some(air);
        let groups = Groups::build(region, before, |include| {
            if selection.is_cuboid() {
                session.visit_destinations(cuboid_points(region), include)
            } else {
                session.visit_destinations(selection.points(), include)
            }
        })?;
        for &first in &groups.first {
            let origin = region.point_at(first as usize);
            let Some(chunk) = self.read_chunk(session, snapshot, origin.x >> 4, origin.z >> 4)?
            else {
                continue;
            };
            for (p, current) in groups.points(first) {
                let (state, tag) = chunk.at(p, air);
                session.set_full(p, state, current, tag)?;
                if mask == Destination::Immediate {
                    // The second mask test can see previous neighbor updates.
                    session.flush()?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cuboid_chunk_and_row_order_are_both_x_first() {
        let region = CuboidRegion::new(Point::new(-1, 0, 15), Point::new(1, 1, 17));
        let chunks: Vec<_> = columns(region).map(|(x, z, _)| (x, z)).collect();
        assert_eq!(chunks, [(-1, 0), (-1, 1), (0, 0), (0, 1)]);
        let column = columns(region).last().unwrap().2;
        let first: Vec<_> = cuboid_points(column).take(5).collect();
        assert_eq!(
            first,
            [
                Point::new(0, 0, 16),
                Point::new(0, 0, 17),
                Point::new(0, 1, 16),
                Point::new(0, 1, 17),
                Point::new(1, 0, 16)
            ]
        );
    }

    #[test]
    fn chunk_partition_covers_reversed_selection_once_across_negative_coordinates() {
        let region = CuboidRegion::new(Point::new(16, 19, 0), Point::new(-17, -2, -17));
        let mut seen = vec![false; region.checked_len().unwrap()];
        let mut count = 0;
        for (x, z, column) in columns(region) {
            count += 1;
            for p in column.points() {
                assert_eq!((x, z), (p.x >> 4, p.z >> 4));
                let index = region.index(p).unwrap();
                assert!(!std::mem::replace(&mut seen[index], true));
            }
        }
        assert_eq!(count, 12);
        assert!(seen.into_iter().all(|value| value));
    }
}
