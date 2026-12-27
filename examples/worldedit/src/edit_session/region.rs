// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Selection masks see the source before Pattern.applyBlock. The change
//! limiter and global mask run only after that pattern has consumed a draw.
use super::{BATCH, EditSession, Error, Mask, Pattern, Result, StateId, reorder::Reorder};
use crate::{math::BlockVector3 as Point, regions::Selection};

impl EditSession<'_, '_, '_> {
    pub(super) fn set_masked_region(
        &mut self,
        shape: &Selection,
        pattern: &mut Pattern,
        mut filter: Option<&mut Mask>,
    ) -> Result<()> {
        if self.state.reorder == Reorder::None {
            // A direct update can remove or change a later neighbor. Make
            // the preceding write visible before testing the next point.
            self.flush()?;
            let mut state = [0];
            for p in shape.points() {
                self.source
                    .snapshot_points_into(&[[p.x, p.y, p.z]], &mut state)?;
                if let Some(id) = self.match_region(p, state[0], &mut filter)? {
                    self.set_pattern(p, pattern, Some(id))?;
                    self.flush()?;
                }
            }
            return Ok(());
        }

        // Fast defers neighbor effects and Multi defers whole writes. Keep
        // original mask inputs across JNI windows, including tag-budget
        // flushes. One state per visited point, no coordinate copy per cell.
        let mut before = Vec::new();
        let result = self.capture_region(shape, &mut filter, &mut before);
        for (raw, p) in before.into_iter().zip(shape.points()) {
            if let Some(id) = StateId::from_raw(raw) {
                self.set_pattern(p, pattern, Some(id))?;
            }
        }
        if result.is_err() {
            // A later failing read cannot erase the earlier accepted prefix.
            self.flush()?;
        }
        result
    }

    fn match_region(
        &mut self,
        point: Point,
        raw: i32,
        filter: &mut Option<&mut Mask>,
    ) -> Result<Option<StateId>> {
        let Some(id) = StateId::from_raw(raw) else {
            return Ok(None);
        };
        if let Some(mask) = filter
            && !mask.at(&mut self.state.blocks, self.source, point, id)?
        {
            return Ok(None);
        }
        Ok(Some(id))
    }

    fn capture_region(
        &mut self,
        shape: &Selection,
        filter: &mut Option<&mut Mask>,
        before: &mut Vec<i32>,
    ) -> Result<()> {
        let cells = shape.bounds.checked_len()?;
        let mut points = shape.points();
        // Include the one failing write so set_pattern advances the RNG
        // and the normal limiter reports its error. Rejected source rows
        // do not consume budget. A rejected global mask does consume it.
        let mut attempts = self
            .limit
            .as_ref()
            .map_or(cells, |limit| limit.remaining as usize + 1);
        let mut coords = Vec::new();
        let mut buffer = Vec::new();
        while attempts != 0 {
            coords.clear();
            coords.extend(
                points
                    .by_ref()
                    .take(attempts.min(BATCH))
                    .map(|p| [p.x, p.y, p.z]),
            );
            if coords.is_empty() {
                break;
            }
            buffer.resize(coords.len(), -1);
            self.source.snapshot_points_into(&coords, &mut buffer)?;
            let mut positions = coords.iter();
            record_inputs(&buffer, before, &mut attempts, |raw| {
                let &[x, y, z] = positions.next().expect("one position per snapshot row");
                Ok(self
                    .match_region(Point::new(x, y, z), raw, filter)?
                    .is_some())
            })?;
        }
        Ok(())
    }
}

fn record_inputs(
    states: &[i32],
    before: &mut Vec<i32>,
    attempts: &mut usize,
    mut matches: impl FnMut(i32) -> Result<bool>,
) -> Result<()> {
    debug_assert!(states.len() <= *attempts);
    before
        .try_reserve(states.len())
        .map_err(|_| Error::message("Too many blocks in the operation."))?;
    for &raw in states {
        if matches(raw)? {
            before.push(raw);
            *attempts -= 1;
        } else {
            before.push(-1);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replacement_filter_only_charges_matching_rows_and_keeps_failure_prefix() {
        let mut saved = Vec::new();
        // Two permitted attempts, plus the one that emits the limit error.
        let mut attempts = 3;
        record_inputs(
            &[3, 4, 5],
            &mut saved,
            &mut attempts,
            |state| Ok(state == 4),
        )
        .unwrap();
        assert_eq!(attempts, 2);
        assert_eq!(saved, [-1, 4, -1]);
        let failure = record_inputs(&[7, 8], &mut saved, &mut attempts, |state| {
            if state == 8 {
                return Err(Error::message("mask failed"));
            }
            Ok(true)
        });
        assert!(matches!(failure,Err(Error::User(s)) if s=="mask failed"));
        assert_eq!(attempts, 1);
        assert_eq!(saved, [-1, 4, -1, 7]);
    }
}
