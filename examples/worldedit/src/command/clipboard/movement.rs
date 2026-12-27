// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! EditSession.moveRegion sends each source block to ForgetfulExtentBuffer
//! before applying its replacement. Only destinations inside the source
//! selection are deferred. This order is visible in a limited, partial edit.
use super::{BlockArrayClipboard, Pattern, Point, Result};
use crate::{edit_session::EditSession, extent::clipboard::Palette};
use fabric::server::blocks::StateId;

enum Write {
    Copy(usize),
    Replace,
}

pub(super) fn apply(
    edit: &mut EditSession,
    data: &BlockArrayClipboard,
    palette: &Palette,
    offset: Point,
    replacement: &mut Pattern,
) -> Result<usize> {
    visit(data, palette, offset, |at, state, action| match action {
        Write::Copy(index) => edit.queue(at, state, None, data.entities.get(&index)),
        Write::Replace => {
            let sample = replacement.sample(at);
            edit.queue(at, sample.state, Some(state), sample.tag)
        }
    })
}

fn visit(
    data: &BlockArrayClipboard,
    palette: &Palette,
    offset: Point,
    mut write: impl FnMut(Point, StateId, Write) -> Result<bool>,
) -> Result<usize> {
    let mut changed = 0;
    let mut deferred = false;
    for (index, from, state) in data.selected(palette) {
        let to = from + offset;
        let buffered = data.selection.contains(to);
        deferred |= buffered;
        let copied = buffered || write(to, state, Write::Copy(index))?;
        // CombinedRegionFunction runs both actions, even if the first succeeded.
        let replaced = write(from, state, Write::Replace)?;
        changed += usize::from(copied || replaced);
    }
    if deferred {
        // Translation is one-to-one. Replaying the immutable source reproduces
        // the buffer's insertion order without retaining a second volume.
        for (index, from, state) in data.selected(palette) {
            let to = from + offset;
            if data.selection.contains(to) {
                write(to, state, Write::Copy(index))?;
            }
        }
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Error, regions::CuboidRegion};
    use std::{collections::HashMap, sync::Arc};

    fn line(ids: &[i32]) -> BlockArrayClipboard {
        let start = Point::new(30, 160, 30);
        let end = start + Point::EAST * (ids.len() as i32 - 1);
        BlockArrayClipboard {
            selection: CuboidRegion::new(start, end).into(),
            origin: start,
            states: ids.iter().map(|&v| StateId::from_raw(v).unwrap()).collect(),
            biomes: None,
            entities: Default::default(),
            occupants: Vec::new(),
            stored: Vec::new(),
        }
    }

    #[test]
    fn one_change_copies_the_tagged_block_before_attempting_source_removal() {
        let mut clip = line(&[1]);
        clip.entities.insert(0, Arc::from([10, 0, 0, 0]));
        let mut writes = Vec::new();
        let result = visit(
            &clip,
            &Palette::Identity,
            Point::EAST,
            |at, state, action| {
                if !writes.is_empty() {
                    assert!(matches!(action, Write::Replace));
                    return Err(Error::ChangeLimit(1));
                }
                let Write::Copy(index) = action else {
                    panic!("expected destination before source removal");
                };
                writes.push((at, state, clip.entities[&index].clone()));
                Ok(true)
            },
        );
        assert!(matches!(result, Err(Error::ChangeLimit(1))));
        assert_eq!(
            writes,
            [(
                clip.origin + Point::EAST,
                clip.states[0],
                clip.entities[&0].clone()
            )]
        );
    }

    #[test]
    fn each_prefix_preserves_the_order_in_both_directions() {
        let clip = line(&[1, 2]);
        let east = [[0, 0, 2, 0], [0, 0, 2, 2], [0, 0, 0, 2], [0, 0, 1, 2]];
        let west = [[1, 1, 2, 0], [1, 0, 2, 0], [1, 0, 0, 0], [1, 2, 0, 0]];
        for (step, prefixes) in [(1, east), (-1, west)] {
            for (n, expected) in prefixes.into_iter().enumerate() {
                let mut cells = [0, 1, 2, 0];
                let mut remaining = n + 1;
                let mut history = Vec::new();
                let result = visit(
                    &clip,
                    &Palette::Identity,
                    Point::EAST * step,
                    |at, state, action| {
                        if remaining == 0 {
                            return Err(Error::ChangeLimit((n + 1) as i32));
                        }
                        remaining -= 1;
                        let index = (at.x - 29) as usize;
                        let next = match action {
                            Write::Copy(_) => state.raw(),
                            Write::Replace => 0,
                        };
                        history.push((index, cells[index], next));
                        cells[index] = next;
                        Ok(true)
                    },
                );
                if n < 3 {
                    assert!(matches!(result, Err(Error::ChangeLimit(_))));
                } else {
                    assert_eq!(result.unwrap(), 2);
                }
                assert_eq!(cells, expected);
                for &(i, before, _) in history.iter().rev() {
                    cells[i] = before;
                }
                assert_eq!(cells, [0, 1, 2, 0]);
                for &(i, _, after) in &history {
                    cells[i] = after;
                }
                assert_eq!(cells, expected);
            }
        }
    }

    #[test]
    fn source_filter_does_not_shrink_the_overlap_region() {
        let clip = line(&[1, 2, 1]);
        let palette = Palette::Remapped(HashMap::from([
            (clip.states[0], Some(clip.states[0])),
            (clip.states[1], None),
        ]));
        let mut positions = Vec::new();
        let count = visit(&clip, &palette, Point::EAST, |at, _, _| {
            positions.push(at.x);
            Ok(true)
        })
        .unwrap();
        assert_eq!(positions, [30, 33, 32, 31]);
        assert_eq!(count, 2);
    }

    #[test]
    fn the_destination_mask_never_short_circuits_the_source_attempt() {
        let clip = line(&[1]);
        for allow in [[true, true], [true, false], [false, true], [false, false]] {
            let mut permitted = allow.into_iter();
            let count = visit(&clip, &Palette::Identity, Point::EAST, |_, _, _| {
                Ok(permitted.next().unwrap())
            })
            .unwrap();
            assert!(permitted.next().is_none());
            assert_eq!(count, usize::from(allow[0] || allow[1]));
        }
    }
}
