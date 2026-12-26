// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! BlockDistributionCounter and SelectionCommands.BlockDistributionResult.
use super::{
    Arguments, Call,
    arguments::integer,
    clipboard,
    feedback::{GOLD, GRAY, PURPLE, YELLOW, rich},
    pagination::Page,
};
use crate::{
    Error, Result,
    function::{Mask, split_state},
};
use fabric::server::{blocks::StateId, chat::RichSpan};
use std::{collections::HashMap, sync::Arc};

#[derive(Default)]
struct Counter {
    // Only distinct states reach the block catalog. Evaluate source masks
    // before this cache so future position-dependent filters see every cell.
    // Keep insertion order separately. WorldEdit reverses its stable sort,
    // so ties are in reverse first-encounter order, not block name order.
    slots: HashMap<StateId, Option<usize>>,
    groups: HashMap<StateId, usize>,
    rows: Vec<Count>,
}

#[derive(Clone, Copy)]
pub(crate) struct Count {
    state: StateId,
    amount: usize,
}

impl Counter {
    fn add(
        &mut self,
        state: StateId,
        mut classify: impl FnMut(StateId) -> Result<Option<StateId>>,
    ) -> Result<()> {
        let slot = if let Some(&slot) = self.slots.get(&state) {
            slot
        } else {
            let slot = if let Some(key) = classify(state)? {
                let ordered = *self.groups.entry(key).or_insert_with(|| {
                    let index = self.rows.len();
                    self.rows.push(Count {
                        state: key,
                        amount: 0,
                    });
                    index
                });
                Some(ordered)
            } else {
                None
            };
            self.slots.insert(state, slot);
            slot
        };
        if let Some(slot) = slot {
            self.rows[slot].amount += 1;
        }
        Ok(())
    }

    fn sorted(mut self) -> Arc<[Count]> {
        self.rows.sort_by_key(|row| row.amount);
        self.rows.reverse();
        self.rows.into()
    }
}

fn count(
    call: &mut Call,
    clipboard: bool,
    separate: bool,
    mut mask: Option<Mask>,
) -> Result<Arc<[Count]>> {
    let mut counter = Counter::default();
    let mut add = |call: &mut Call, state: StateId| {
        if let Some(filter) = &mut mask
            && !filter.test(&mut call.state.blocks, call.source, state)?
        {
            return Ok(());
        }
        counter.add(state, |state| {
            if separate {
                return Ok(Some(state));
            }
            let name = call.state.blocks.info(call.source, state)?;
            let (block, props) = split_state(&name.name);
            if props.is_empty() {
                return Ok(Some(state));
            }
            let key = block.to_owned();
            call.block(&key).map(Some)
        })
    };
    if clipboard {
        let holder = clipboard::holder(call)?;
        for &state in &holder.data.states {
            add(call, state)?;
        }
    } else {
        let selection = call.selection()?;
        let region = selection.bounds;
        region.checked_len()?;
        let mut states = Vec::new();
        for tile in region.tiles() {
            let len = tile
                .size()
                .ok_or_else(|| Error::message("Outside the world."))?;
            states.resize(len, 0);
            call.source.snapshot_into(tile, &mut states)?;
            let tile_bounds = crate::regions::CuboidRegion::new(tile.min.into(), tile.max.into());
            for (point, &raw) in tile_bounds.points().zip(&states) {
                if selection.round.is_some_and(|shape| !shape.contains(point)) {
                    continue;
                }
                add(
                    call,
                    StateId::from_raw(raw).ok_or_else(|| Error::message("Outside the world."))?,
                )?;
            }
        }
    }
    Ok(counter.sorted())
}

fn columns(amount: usize, total: usize) -> (String, String) {
    let pct = amount as f64 / total as f64 * 100.;
    // Formatter rounds the decimal rendering of the double half up.
    // Binary rounding to nearest-even differs at e.g. 1/64 = 1.5625%.
    let decimal = pct.to_string();
    let fraction = decimal.split_once('.').map_or("", |(_, digits)| digits);
    let digits = fraction.bytes().chain(std::iter::repeat(b'0')).take(4);
    let ten_thousandths = digits.fold(pct as u32, |n, digit| n * 10 + u32::from(digit - b'0'));
    let rounded = (ten_thousandths + 5) / 10;
    let prefix = if pct < 10. { "  " } else { "" };
    let extra = total.ilog10() - amount.ilog10();
    let padding = if extra == 0 { 2 } else { 2 * extra + 1 };
    (
        format!("{prefix}{}.{:03}%  ", rounded / 1000, rounded % 1000),
        format!("{amount}{}", " ".repeat(padding as usize)),
    )
}

struct Line {
    percent: String,
    amount: String,
    translation: String,
    tooltip: String,
    non_default: bool,
}

impl Line {
    fn new(call: &mut Call, row: Count, total: usize, separate: bool) -> Result<Self> {
        let info = call.state.blocks.info(call.source, row.state)?;
        let (key, properties) = split_state(&info.name);
        let key = key.to_owned();
        let has_properties = !properties.is_empty();
        let non_default = separate && has_properties && call.block(&key)? != row.state;
        let translation = format!("block.{}", key.replace([':', '/'], "."));
        let tooltip = if non_default {
            call.state.blocks.info(call.source, row.state)?.name.clone()
        } else {
            key
        };
        let (percent, amount) = columns(row.amount, total);
        Ok(Self {
            percent,
            amount,
            translation,
            tooltip,
            non_default,
        })
    }

    fn spans(&self) -> Vec<RichSpan<'_>> {
        let mut parts = vec![
            rich(&self.percent, GOLD),
            rich(&self.amount, YELLOW),
            RichSpan::translatable(&self.translation)
                .color(PURPLE)
                .hover(&self.tooltip, Some(GRAY)),
        ];
        if self.non_default {
            parts.push(rich("*", PURPLE).hover(&self.tooltip, Some(GRAY)));
        }
        parts
    }
}

pub(super) fn run(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let page = args
        .option('p')
        .map(|s| integer(s, "[-p <page>]"))
        .transpose()?;
    let mask = args
        .option('m')
        .map(|s| call.mask(s, "[-m <sourceMask>]"))
        .transpose()?;
    args.finish()?;
    call.require_world()?;
    let separate = args.flag('d');
    if page.is_none() {
        let rows = count(call, args.flag('c'), separate, mask)?;
        call.state.distribution = Some(rows);
    }
    let rows = call
        .state
        .distribution
        .clone()
        .ok_or_else(|| Error::message("No previous distribution."))?;
    if rows.is_empty() {
        return Err(Error::message("No blocks counted."));
    }
    let Some(page) = Page::distribution(call, page.unwrap_or(1), rows.len())? else {
        return Ok(());
    };
    let total = rows.iter().map(|entry| entry.amount).sum();
    let lines = rows[page.range()]
        .iter()
        .map(|&entry| Line::new(call, entry, total, separate))
        .collect::<Result<Vec<_>>>()?;
    let total = total.to_string();
    let header = vec![rich("Total Block Count: ", GRAY), rich(&total, GRAY)];
    let command = if separate {
        "//distr -p %page% -d"
    } else {
        "//distr -p %page%"
    };
    page.reply(
        call,
        "Block Distribution",
        command,
        std::iter::once(header).chain(lines.iter().map(Line::spans)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_default_states_without_losing_mask_or_reverse_encounter_order() {
        let [dirt, default, log_x, log_y, air] =
            [2, 6, 7, 8, 9].map(|i| StateId::from_raw(i).unwrap());
        let mut histogram = Counter::default();
        let mut evaluated = Vec::new();
        for state in [air, dirt, log_x, log_y, default, default, dirt, air] {
            histogram
                .add(state, |id| {
                    evaluated.push(id);
                    Ok(if id == default {
                        None
                    } else if id == log_x || id == log_y {
                        Some(default)
                    } else {
                        Some(id)
                    })
                })
                .unwrap();
        }
        assert_eq!(evaluated, [air, dirt, log_x, log_y, default]);
        let rows = histogram.sorted();
        assert_eq!(
            rows.iter().map(|row| row.state).collect::<Vec<_>>(),
            [default, dirt, air]
        );
        assert!(rows.iter().all(|row| row.amount == 2));
    }

    #[test]
    fn count_and_percentage_columns_reproduce_java_padding() {
        assert_eq!(columns(1, 64), ("  1.563%  ".into(), "1   ".into()));
        assert_eq!(columns(63, 64), ("98.438%  ".into(), "63  ".into()));
        assert_eq!(columns(98, 343), ("28.571%  ".into(), "98   ".into()));
        assert_eq!(columns(5, 1000), ("  0.500%  ".into(), "5       ".into()));
        assert_eq!(columns(1, 2), ("50.000%  ".into(), "1  ".into()));
    }
}
