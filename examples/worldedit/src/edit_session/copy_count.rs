// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! ForwardExtentCopy counts each successful region function once.
//! MultiStageReorder queues every admitted write but returns false
//! when the original block state is equal, even if the tag changed.
use super::{BATCH, EditSession, Point, Result, StateId, reorder::Reorder};

#[derive(Default)]
pub(crate) struct CopyCount {
    compare: bool,
    changed: usize,
    positions: Vec<[i32; 3]>,
    requested: Vec<i32>,
    previous: Vec<i32>,
}

impl EditSession<'_, '_, '_> {
    pub(crate) fn copy_count(&self) -> CopyCount {
        CopyCount {
            compare: self.state.reorder == Reorder::Multi,
            ..Default::default()
        }
    }
}

impl CopyCount {
    pub(crate) fn compares(&self) -> bool {
        self.compare
    }

    pub(crate) fn copied(
        &mut self,
        edit: &mut EditSession,
        at: Point,
        state: StateId,
    ) -> Result<()> {
        if !self.compare {
            self.changed += 1;
            return Ok(());
        }
        self.positions.push([at.x, at.y, at.z]);
        self.requested.push(state.raw());
        if self.positions.len() == BATCH {
            self.read(edit)?;
        }
        Ok(())
    }

    fn read(&mut self, edit: &mut EditSession) -> Result<()> {
        if self.positions.is_empty() {
            return Ok(());
        }
        // The MULTI queue cannot commit at an ordinary transfer boundary.
        // Read admitted destinations from the same unmodified extent,
        // after both masks and the change limit have accepted the row.
        self.previous.resize(self.positions.len(), -1);
        edit.source
            .snapshot_points_into(&self.positions, &mut self.previous)?;
        self.changed += different(&self.requested, &self.previous)?;
        self.positions.clear();
        self.requested.clear();
        Ok(())
    }
    pub(crate) fn finish(mut self, edit: &mut EditSession) -> Result<usize> {
        self.read(edit)?;
        Ok(self.changed)
    }
}

fn different(requested: &[i32], previous: &[i32]) -> Result<usize> {
    if previous.contains(&-1) {
        return Err(crate::Error::message("Outside the world."));
    }
    Ok(requested
        .iter()
        .zip(previous)
        .filter(|(new, old)| new != old)
        .count())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_copy_compares_against_its_original_destination() {
        let original = vec![2; BATCH];
        let mut writes = original.clone();
        assert_eq!(different(&writes, &original).unwrap(), 0);
        writes[0] = 0;
        writes[BATCH - 1] = 1;
        assert_eq!(different(&writes, &original).unwrap(), 2);
        assert_eq!(different(&[3, 2, 3], &[2, 2, 2]).unwrap(), 2);
        assert!(different(&[2], &[-1]).is_err());
    }
}
