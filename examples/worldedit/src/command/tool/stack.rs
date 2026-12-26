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
    let batch = call
        .source
        .snapshot_points_with_entities(&[[origin.x, origin.y, origin.z]])?;
    let Some(state) = StateId::from_raw(batch.states[0]) else {
        return Ok(false);
    };
    let position = call.pos;
    let mut point = origin;
    let mut left = range;
    let mut coords = Vec::with_capacity(32);
    let mut states = [-1; 32];
    match call.edit(|edit| {
        while left > 0 {
            coords.clear();
            while left > 0 && coords.len() < states.len() {
                point = point + direction;
                if !point.in_world(position) {
                    left = 0;
                    break;
                }
                coords.push([point.x, point.y, point.z]);
                left -= 1;
            }
            if coords.is_empty() {
                break;
            }
            edit.registry()
                .0
                .snapshot_points_into(&coords, &mut states[..coords.len()])?;
            for (&[x, y, z], &raw) in coords.iter().zip(&states) {
                let Some(before) = StateId::from_raw(raw) else {
                    return Ok(());
                };
                let (source, blocks) = edit.registry();
                if !mask.test(blocks, source, before)? {
                    return Ok(());
                }
                edit.set_full(
                    Point::new(x, y, z),
                    state,
                    Some(before),
                    batch.entities.get(0),
                )?;
            }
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
