// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! ForwardExtentCopy visits blocks, then biomes. On a move only the
//! overlapping destinations are buffered and replayed in those two phases.
use super::{BlockArrayClipboard, Pattern, Point, Result};
use crate::{
    edit_session::{Destination, EditSession},
    extent::clipboard::Palette,
};
use fabric::server::blocks::StateId;

enum Write {
    Copy(usize),
    Replace,
}

/// A translation is one-to-one. For a biome transfer under a global
/// block mask, retain its original answer across flushes and replacement
/// writes. One bit per source cell, at most 2 MiB per operation.
struct Accepted(Vec<u64>);

impl Accepted {
    fn new(count: usize) -> Result<Self> {
        let words = count.div_ceil(64);
        let mut bits = Vec::new();
        bits.try_reserve_exact(words)
            .map_err(|_| crate::Error::message("Clipboard too large."))?;
        bits.resize(words, 0);
        Ok(Self(bits))
    }

    fn record(&mut self, index: usize, accepted: bool) {
        if accepted && !self.0.is_empty() {
            self.0[index / 64] |= 1u64 << (index % 64);
        }
    }

    fn get(&self, index: usize) -> Option<bool> {
        self.0
            .get(index / 64)
            .map(|word| word & (1u64 << (index % 64)) != 0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BiomePass {
    Stack,
    Move,
    Replay,
}

fn biome_rows<'a>(
    data: &'a BlockArrayClipboard,
    palette: &'a Palette,
    offset: Point,
    pass: BiomePass,
) -> impl Iterator<Item = (usize, Point, bool)> + 'a {
    data.selected_points().filter_map(move |(i, p)| {
        // Stacking has no source function. It copies biomes even
        // where the source mask omitted a block. Moving has one, so
        // it retests the original states behind the edit buffer.
        let included = palette.destination(data.states[i]).is_some();
        let at = p + offset;
        if pass != BiomePass::Stack
            && (!included || data.selection.contains(at) != (pass == BiomePass::Replay))
        {
            return None;
        }
        Some((i, at, included))
    })
}

pub(super) fn apply(
    edit: &mut EditSession,
    data: &BlockArrayClipboard,
    palette: &Palette,
    offset: Point,
    mut replacement: Option<&mut Pattern>,
) -> Result<usize> {
    let moving = replacement.is_some();
    let track = data.biomes.is_some() && edit.destination() != Destination::Any;
    let mut accepted = Accepted::new(if track { data.states.len() } else { 0 })?;
    let (mut changed, overlap) =
        start(
            data,
            palette,
            offset,
            moving,
            |at, state, action| match action {
                Write::Copy(index) => {
                    let admitted = edit.queue(at, state, None, data.entities.get(&index))?;
                    accepted.record(index, admitted);
                    Ok(admitted)
                }
                Write::Replace => {
                    let sample = replacement
                        .as_mut()
                        .expect("only a move replaces blocks")
                        .sample(at);
                    edit.queue(at, sample.state, Some(state), sample.tag)
                }
            },
        )?;

    let biomes = |edit: &mut EditSession, accepted: &Accepted, pass| -> Result<usize> {
        let Some(biomes) = &data.biomes else {
            return Ok(0);
        };
        let rows = biome_rows(data, palette, offset, pass).map(|(i, at, included)| {
            let key = &biomes.palette[biomes.cells[i] as usize];
            (at, key, if included { accepted.get(i) } else { None })
        });
        edit.copy_biomes(rows)
    };
    changed += biomes(
        edit,
        &accepted,
        if moving {
            BiomePass::Move
        } else {
            BiomePass::Stack
        },
    )?;
    if overlap != 0 {
        replay(data, palette, offset, |to, state, index| {
            // The destination mask observes the pre-move state, even
            // after the original was removed in a previous batch.
            let before = data.states[data
                .selection
                .bounds
                .index(to)
                .expect("buffered destination inside clipboard")];
            let admitted = edit.queue(to, state, Some(before), data.entities.get(&index))?;
            accepted.record(index, admitted);
            Ok(())
        })?;
        if data.biomes.is_some() {
            biomes(edit, &accepted, BiomePass::Replay)?;
            // ForgetfulExtentBuffer always acknowledges an overlapping
            // write. Replaying its contents does not add to the count.
            changed += overlap;
        }
    }
    Ok(changed)
}

fn start(
    data: &BlockArrayClipboard,
    palette: &Palette,
    offset: Point,
    moving: bool,
    mut write: impl FnMut(Point, StateId, Write) -> Result<bool>,
) -> Result<(usize, usize)> {
    let mut changed = 0;
    let mut overlap = 0;
    for (index, from, state) in data.selected(palette) {
        let to = from + offset;
        let buffered = moving && data.selection.contains(to);
        overlap += usize::from(buffered);
        let copied = buffered || write(to, state, Write::Copy(index))?;
        // CombinedRegionFunction runs both actions, even if the first succeeded.
        let replaced = moving && write(from, state, Write::Replace)?;
        changed += usize::from(copied || replaced);
    }
    Ok((changed, overlap))
}

fn replay(
    data: &BlockArrayClipboard,
    palette: &Palette,
    offset: Point,
    mut copy: impl FnMut(Point, StateId, usize) -> Result<()>,
) -> Result<()> {
    for (index, from, state) in data.selected(palette) {
        let to = from + offset;
        if data.selection.contains(to) {
            copy(to, state, index)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Error, regions::CuboidRegion};
    use std::{collections::HashMap, sync::Arc};

    #[test]
    fn biome_visits_distinguish_moves_from_stacks_and_keep_overlap_order() {
        let clip = line(&[1, 2, 1, 1]);
        let palette = Palette::Remapped(HashMap::from([
            (clip.states[0], Some(clip.states[0])),
            (clip.states[1], None),
        ]));
        let rows = |distance, pass| {
            biome_rows(&clip, &palette, Point::EAST * distance, pass)
                .map(|(i, p, matched)| (i, p.x, matched))
                .collect::<Vec<_>>()
        };
        assert_eq!(rows(1, BiomePass::Move), [(3, 34, true)]);
        assert_eq!(rows(1, BiomePass::Replay), [(0, 31, true), (2, 33, true)]);
        assert_eq!(
            rows(4, BiomePass::Stack),
            [(0, 34, true), (1, 35, false), (2, 36, true), (3, 37, true)]
        );
    }

    fn visit(
        data: &BlockArrayClipboard,
        palette: &Palette,
        offset: Point,
        mut write: impl FnMut(Point, StateId, Write) -> Result<bool>,
    ) -> Result<usize> {
        let (changed, overlap) = start(data, palette, offset, true, &mut write)?;
        if overlap != 0 {
            replay(data, palette, offset, |at, state, index| {
                write(at, state, Write::Copy(index)).map(|_| ())
            })?;
        }
        Ok(changed)
    }

    #[test]
    fn copied_biomes_keep_destination_decisions_across_word_and_transfer_boundaries() {
        let mut answers = Accepted::new(65_537).unwrap();
        for i in [0, 63, 65, 65_535, 65_536] {
            answers.record(i, true);
        }
        answers.record(64, false);
        for i in 0..=65_536 {
            assert_eq!(
                answers.get(i),
                Some(matches!(i, 0 | 63 | 65 | 65_535 | 65_536))
            );
        }
        assert_eq!(Accepted::new(0).unwrap().get(0), None);
    }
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
