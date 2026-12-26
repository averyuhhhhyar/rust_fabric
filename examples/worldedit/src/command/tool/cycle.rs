// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! BlockDataCyler selects a property with the secondary action and advances
//! its value with the primary action. Keep the rest of the state and its NBT.
use super::{Call, Point, Result};
use crate::{
    Error,
    command::feedback::{PURPLE, span},
    function::split_state,
};
use fabric::server::blocks::{BlockProperty, StateId};

fn select(available: &[BlockProperty], previous: Option<&str>, advance: bool) -> Option<usize> {
    if available.is_empty() {
        return None;
    }
    let index = previous.map_or(Some(0), |name| {
        available
            .iter()
            .position(|candidate| candidate.name == name)
    });
    Some(index.map_or(0, |i| (i + usize::from(advance)) % available.len()))
}

fn update(current: &str, property: &BlockProperty) -> Option<(String, String)> {
    let (key, values) = split_state(current);
    let mut result = format!("{key}[");
    let mut display = None;
    for (i, entry) in values.split(',').enumerate() {
        if i > 0 {
            result.push(',');
        }
        let (name, value) = entry.split_once('=')?;
        if name == property.name {
            let index = property.values.iter().position(|v| v == value)?;
            let next = &property.values[(index + 1) % property.values.len()];
            result.push_str(name);
            result.push('=');
            result.push_str(next);
            display = Some(next.clone());
        } else {
            result.push_str(entry);
        }
    }
    result.push(']');
    Some((result, display?))
}

pub(super) fn cycle(
    call: &mut Call,
    p: Point,
    forward: bool,
    selected: &mut Option<String>,
) -> Result<bool> {
    let batch = call
        .source
        .snapshot_points_with_entities(&[[p.x, p.y, p.z]])?;
    let Some(state) = StateId::from_raw(batch.states[0]) else {
        return Ok(false);
    };
    let current = &call.state.blocks.info(call.source, state)?.name;
    let available = call
        .source
        .block_properties(split_state(current).0)?
        .unwrap_or_default();
    let failure = || Error::message("That block's data cannot be cycled!");
    let index = select(&available, selected.as_deref(), !forward).ok_or_else(failure)?;
    let property = &available[index];
    *selected = Some(property.name.clone());
    if !forward {
        call.source.reply_styled(&[
            span("Now cycling ", PURPLE),
            span(&property.name, PURPLE),
            span(".", PURPLE),
        ])?;
        return Ok(true);
    }
    let (updated, value) = update(current, property).ok_or_else(failure)?;
    let next = call.block(&updated)?;
    match call.edit(|edit| edit.set_full(p, next, Some(state), batch.entities.get(0))) {
        Ok(_) => call.source.reply_styled(&[
            span("Value of ", PURPLE),
            span(&property.name, PURPLE),
            span(" is now ", PURPLE),
            span(&value, PURPLE),
            span(".", PURPLE),
        ])?,
        Err(Error::ChangeLimit(_)) => {
            return Err(Error::message("Max blocks change limit reached."));
        }
        Err(error) => return Err(error),
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn property_cycle_preserves_others_and_wraps() {
        let prop = BlockProperty {
            name: "axis".into(),
            values: ["x", "y", "z"].map(str::to_owned).into(),
        };
        assert_eq!(
            update("test:pillar[top=false,axis=z,power=9]", &prop),
            Some(("test:pillar[top=false,axis=x,power=9]".into(), "x".into()))
        );
        let properties = [
            prop,
            BlockProperty {
                name: "power".into(),
                values: Vec::new(),
            },
        ];
        assert_eq!(select(&properties, None, false), Some(0));
        assert_eq!(select(&properties, None, true), Some(1));
        assert_eq!(select(&properties, Some("power"), true), Some(0));
        assert_eq!(select(&properties, Some("facing"), true), Some(0));
        assert_eq!(select(&[], None, true), None);
    }
}
