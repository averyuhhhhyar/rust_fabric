// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! SnapshotRestore. Group a selection into chunk intersections before I/O
//! and commit edits through the ordinary masked, undoable edit session.
use super::fs::Snapshot;
use crate::{
    Error, Result,
    edit_session::{Destination, EditSession},
    function::split_state,
    math::BlockVector3 as Point,
    regions::CuboidRegion,
    world::chunk::anvil_chunk_18::{Chunk, Compound},
};
use fabric::server::blocks::StateId;
use fastnbt::Value;

#[derive(Default)]
pub(crate) struct Restore {
    pub loaded: usize,
    pub missing: usize,
    pub errors: usize,
    pub last_error: Option<String>,
}

fn columns(region: CuboidRegion) -> impl Iterator<Item = (i32, i32, CuboidRegion)> {
    let (min, max) = (region.min(), region.max());
    (min.z >> 4..=max.z >> 4).flat_map(move |z| {
        (min.x >> 4..=max.x >> 4).map(move |x| {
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

impl Restore {
    pub(crate) fn apply(
        &mut self,
        session: &mut EditSession,
        region: CuboidRegion,
        snapshot: &mut Snapshot,
    ) -> Result<()> {
        region.checked_len()?;
        let (source, registry) = session.registry();
        let air = registry.state(source, "minecraft:air", "[snapshot]")?;
        for (x, z, column) in columns(region) {
            let before = match session.destination(column)? {
                Destination::Excluded => continue,
                Destination::Any => None,
                Destination::Check(states) => Some(states),
            };
            let chunk =
                match Chunk::read(snapshot, x, z, |name, props| resolve(session, name, props)) {
                    Ok(Some(chunk)) => chunk,
                    Ok(None) => {
                        self.missing += 1;
                        continue;
                    }
                    Err(Error::User(message)) => {
                        self.errors += 1;
                        self.last_error = Some(message);
                        continue;
                    }
                    Err(err) => return Err(err),
                };
            self.loaded += 1;
            for (index, p) in column.points().enumerate() {
                let (state, tag) = chunk.at(p, air);
                session.set_full(p, state, before.as_ref().map(|states| states[index]), tag)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
