// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! StackTool copies the entire clicked block along the clicked face.
//! Only the contiguous run admitted by the mask is written.
use super::{Call, Point, Result};
use crate::{Error, function::Mask};
use fabric::{minecraft::Direction, server::blocks::StateId};

fn offset(face: Direction) -> Option<Point> {
    Some(match face {
        Direction::Up => Point::UP,
        Direction::Down => -Point::UP,
        Direction::North => -Point::SOUTH,
        Direction::South => Point::SOUTH,
        Direction::East => Point::EAST,
        Direction::West => -Point::EAST,
        Direction::Unknown(_) => return None,
    })
}

pub(super) fn apply(
    call: &mut Call,
    origin: Point,
    face: Direction,
    range: i32,
    mask: &mut Mask,
) -> Result<bool> {
    let Some(direction) = offset(face) else {
        return Ok(false);
    };
    call.prepare_tool(Some(mask))?;
    let batch = call
        .source
        .snapshot_points_with_entities(&[[origin.x, origin.y, origin.z]])?;
    let Some(state) = StateId::from_raw(batch.states[0]) else {
        return Ok(false);
    };
    let position = call.pos;
    let mut point = origin;
    match call.edit(|edit| {
        for _ in 0..range {
            point = point + direction;
            if !point.in_world(position) {
                break;
            }
            // StackTool disables buffering. A mask failure can stop the tool
            // immediately before a chunk boundary. Do not fetch the next
            // point or its chunk before checking this one and flushing it.
            let mut states = [-1];
            edit.registry()
                .0
                .snapshot_points_into(&[[point.x, point.y, point.z]], &mut states)?;
            let Some(before) = StateId::from_raw(states[0]) else {
                break;
            };
            let (source, blocks) = edit.registry();
            if !mask.at(blocks, source, point, before)? {
                break;
            }
            // Cap the visited prefix, not the declared range. The first
            // obstruction or change limit may stop an INT_MAX range early.
            crate::regions::CuboidRegion::new(origin + direction, point).checked_len()?;
            edit.set_full(point, state, Some(before), batch.entities.get(0))?;
            edit.flush()?;
        }
        Ok(())
    }) {
        Ok(_) | Err(Error::ChangeLimit(_)) => Ok(true),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_six_clicked_faces_are_outward() {
        let mut directions = std::collections::HashSet::new();
        for raw in 0..6 {
            let step = offset(Direction::from_ordinal(raw)).unwrap();
            assert_eq!(step.squared_length(), 1.);
            directions.insert(step);
        }
        assert_eq!(directions.len(), 6);
        assert_eq!(offset(Direction::North), Some(Point::new(0, 0, -1)));
        assert_eq!(offset(Direction::Unknown(7)), None);
    }
}
