// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! SurvivalModeExtent delegates air writes to the world's simulateBlockMine
//! only when drops are enabled. Other operations keep their ordinary writer.
use super::{BATCH, ChangeSet, EditSession, Error, Point, Result, StateId};
use fabric::server::blocks::{BlockDrops, DestroyStop};

pub(crate) struct Mining {
    air: StateId,
    drops: bool,
    remember: bool,
    points: Vec<[i32; 3]>,
}
impl Mining {
    pub fn new(air: StateId, drops: bool, remember: bool) -> Self {
        Self {
            air,
            drops,
            remember,
            points: Vec::new(),
        }
    }
    pub fn push(&mut self, edit: &mut EditSession, p: Point, before: StateId) -> Result<()> {
        if !self.drops {
            return edit.set_known(p, self.air, Some(before));
        }
        if edit.admit(p, Some(before), None)? {
            self.points.push([p.x, p.y, p.z]);
            if self.points.len() == BATCH {
                self.destroy(edit)?;
            }
        }
        Ok(())
    }

    pub fn finish(mut self, edit: &mut EditSession) -> Result<()> {
        if self.drops {
            self.destroy(edit)?;
        } else {
            edit.flush()?;
        }
        // Only the area and recursive tools call LocalSession.remember.
        if !self.remember {
            edit.history = ChangeSet::default();
        }
        Ok(())
    }

    fn destroy(&mut self, edit: &mut EditSession) -> Result<()> {
        let mut points = std::mem::take(&mut self.points);
        let mut remaining = points.as_slice();
        while !remaining.is_empty() {
            let old = edit.source.destroy_blocks(remaining, BlockDrops::Spawn)?;
            let count = old.states.len();
            let (done, rest) = remaining.split_at(count);
            if self.remember {
                for (row, (&[x, y, z], raw)) in done.iter().zip(old.states).enumerate() {
                    if let Some(id) = StateId::from_raw(raw) {
                        edit.history.affected += 1;
                        edit.history.record(
                            Point::new(x, y, z).into(),
                            id,
                            self.air,
                            old.entities.get(row),
                            None,
                        );
                    }
                }
            }
            match old.stopped {
                Some(DestroyStop::Refused) => {
                    return Err(Error::message("Block destruction was refused."));
                }
                Some(DestroyStop::EntityLimit) if count == 0 => {
                    return Err(Error::message(
                        "A block entity exceeds the undo buffer limit.",
                    ));
                }
                _ => remaining = rest,
            }
        }
        points.clear();
        self.points = points;
        Ok(())
    }
}
