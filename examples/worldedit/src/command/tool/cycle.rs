// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! BlockDataCyler selects a property with the secondary action and advances
//! its value with the primary action. Keep the rest of the state and its NBT.
use super::{Call, Point, Result, Tool};
use crate::{
    Error,
    command::feedback::{PRIMARY, span},
    function::split_state,
};
use fabric::{
    java::{JObject, Java},
    server::blocks::{BlockProperty, StateId},
};
use std::sync::atomic::{AtomicI64, Ordering};

// A new command, even on the same item, starts a distinct selection.
// The token carries no pointer, player, world or Java reference.
#[derive(Debug)]
pub(super) struct Selection {
    token: i64,
    pub(super) property: Option<String>,
}

impl Selection {
    pub(super) fn new() -> Self {
        static NEXT: AtomicI64 = AtomicI64::new(1);
        Self {
            token: NEXT.fetch_add(1, Ordering::Relaxed),
            property: None,
        }
    }
}

fn with_selection<R>(
    identity: &str,
    item: &str,
    apply: impl FnOnce(&mut Selection) -> R,
) -> Option<R> {
    let actor = crate::local_session::existing(identity)?;
    let mut actor = actor.try_borrow_mut().ok()?;
    let mut tool = actor
        .tool_bindings()
        .tools
        .get(item)?
        .try_borrow_mut()
        .ok()?;
    match &mut *tool {
        Tool::Cycle(selection) => Some(apply(selection)),
        _ => None,
    }
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.SessionCycler")]
fn token(identity: String, item: String) -> i64 {
    with_selection(&identity, &item, |state| state.token).unwrap_or(0)
}

// An empty property requests a read. Only the observed command may
// change its selection. Stale and reentrant handles stay independent.
#[fabric::java_export(class = "dev.rustfabric.worldedit.SessionCycler")]
fn exchange(identity: String, item: String, expected: i64, name: String) -> String {
    with_selection(&identity, &item, |state| {
        if expected != state.token {
            return String::new();
        }
        if name.is_empty() {
            state.property.clone()
        } else {
            state.property.replace(name)
        }
        .unwrap_or_default()
    })
    .unwrap_or_default()
}

// Consult the mutable platform provider as well as the Fabric node.
// -1 denies, 0 allows by list, 1 requires the override permission.
#[fabric::java_method(
    class = "dev.rustfabric.worldedit.CyclePolicy",
    descriptor = "(Lnet/minecraft/commands/CommandSourceStack;Ljava/lang/String;)I"
)]
fn access(java: &mut Java, source: &JObject<'_>, key: &str) -> fabric::Result<i32> {}

// A new tool starts on the first property before advancing. A property
// selected on an unrelated block instead starts at zero after advancing.
fn choice(count: usize, previous: Option<usize>, advance: bool) -> Option<usize> {
    (count != 0).then(|| previous.map_or(0, |i| (i + usize::from(advance)) % count))
}

// -2 denotes a fresh tool and -1 denotes a missing property.
#[fabric::java_export(class = "dev.rustfabric.worldedit.CycleChoice", abi = "panama")]
fn property(count: i32, previous: i32, advance: bool) -> i32 {
    if count <= 0 || previous < -2 || previous >= count {
        return -1;
    }
    let selected = if previous == -2 {
        Some(0)
    } else {
        usize::try_from(previous).ok()
    };
    choice(count as usize, selected, advance).map_or(-1, |i| i as i32)
}

fn select(available: &[BlockProperty], previous: Option<&str>, advance: bool) -> Option<usize> {
    let index = previous.map_or(Some(0), |name| {
        available
            .iter()
            .position(|candidate| candidate.name == name)
    });
    choice(available.len(), index, advance)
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
    let id = split_state(current).0;
    let policy = call
        .source
        .with_source_java(|java, source| access(java, source, id))?;
    if policy != 0
        && (policy != 1
            || !call
                .source
                .has_permission("worldedit:override.data-cycler")?)
    {
        return Err(Error::message(
            "You are not permitted to cycle the data value of that block.",
        ));
    }
    let available = call.source.block_properties(id)?.unwrap_or_default();
    let failure = || Error::message("That block's data cannot be cycled!");
    let index = select(&available, selected.as_deref(), !forward).ok_or_else(failure)?;
    let property = &available[index];
    *selected = Some(property.name.clone());
    if !forward {
        call.source.reply_styled(&[
            span("Now cycling ", PRIMARY),
            span(&property.name, PRIMARY),
            span(".", PRIMARY),
        ])?;
        return Ok(true);
    }
    let (updated, value) = update(current, property).ok_or_else(failure)?;
    let next = call.block(&updated)?;
    match call.edit(|edit| edit.set_full(p, next, Some(state), batch.entities.get(0))) {
        Ok(_) => call.source.reply_styled(&[
            span("Value of ", PRIMARY),
            span(&property.name, PRIMARY),
            span(" is now ", PRIMARY),
            span(&value, PRIMARY),
            span(".", PRIMARY),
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
    fn mirrored_selection_expires_on_rebind_and_busy_reads_do_not_mutate() {
        use crate::local_session;
        use std::{cell::RefCell, rc::Rc};
        local_session::clear();
        let actor = local_session::for_actor("p".to_owned());
        let bind = || {
            let tool = Rc::new(RefCell::new(Tool::Cycle(Selection::new())));
            actor
                .borrow_mut()
                .tool_bindings()
                .tools
                .insert("i".into(), Rc::clone(&tool));
            tool
        };
        let first = bind();
        let id = token("p".into(), "i".into());
        assert_ne!(id, 0);
        let set = |name: &str| exchange("p".into(), "i".into(), id, name.into());
        assert_eq!(set("axis"), "");
        {
            let _busy = first.borrow_mut();
            assert_eq!(set("open"), "");
        }
        assert_eq!(set(""), "axis");
        assert_eq!(set("half"), "axis");
        assert_eq!(set(""), "half");
        bind();
        let next = token("p".into(), "i".into());
        assert_ne!(id, next);
        assert_eq!(set("stale"), "");
        assert_eq!(exchange("p".into(), "i".into(), next, String::new()), "");
        assert_eq!(token("missing".into(), "i".into()), 0);
        assert_eq!(token("p".into(), "other".into()), 0);
        local_session::clear();
    }

    #[test]
    fn plugin_and_command_choose_the_same_property() {
        for count in [1, 2, 23] {
            assert_eq!(property(count, -2, false), 0);
            assert_eq!(property(count, -2, true), 1 % count);
            assert_eq!(property(count, -1, true), 0);
            assert_eq!(property(count, count - 1, true), 0);
            assert_eq!(property(count, count - 1, false), count - 1);
            assert_eq!(property(count, count, true), -1);
        }
        assert_eq!(property(0, -2, true), -1);
        assert_eq!(property(-1, -2, true), -1);
        assert_eq!(property(1, -3, true), -1);
    }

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
