// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Public JVM tools share the actor's command bindings and held-item filter.
//! Only a numeric session token and item names survive a callback.

use super::{Point, Tool, Wand, Wands};
use crate::local_session::{self, Actor};
use fabric::java::{JObject, Java};
use fabric::minecraft::{Direction, Player};
use fabric::server::commands::with_java_player;
use std::{cell::RefCell, rc::Rc};

pub(super) const REMOVE: i32 = 0;
pub(super) const SELECT: i32 = 1;
pub(super) const NAVIGATE: i32 = 2;
const CUSTOM: i32 = 3;
const PICK_OFF: i32 = 4;
const PICK_SINGLE: i32 = 5;
const PICK_CUSTOM: i32 = 6;
// A read-only projection. Only command installation may create this binding.
const PLANT: i32 = 7;

impl Wands {
    fn install_binding(&mut self, item: String, action: i32, owner: i64) {
        match action {
            SELECT => self.bind(item, Wand::Selection),
            NAVIGATE => self.bind(item, Wand::Navigation),
            CUSTOM => {
                self.active.remove(&item);
                self.tools.remove(&item);
                self.brushes.remove(&item);
                self.external.insert(item, owner);
            }
            PICK_OFF | PICK_SINGLE | PICK_CUSTOM => {
                self.external_pick = (action == PICK_CUSTOM).then_some(owner);
                self.pickaxe.set_single(action != PICK_OFF);
            }
            _ => {
                self.unbind(&item);
            }
        }
    }

    fn public_binding(&self, item: &str, owner: i64) -> i32 {
        if item.is_empty() {
            return i32::from(!self.pickaxe.items().is_empty());
        }
        match self.active.get(item) {
            Some(Wand::Selection) => SELECT,
            Some(Wand::Navigation) => NAVIGATE,
            None if self.external.get(item) == Some(&owner) => CUSTOM,
            None => match self.tools.get(item).map(|tool| tool.try_borrow()) {
                Some(Ok(tool)) if matches!(*tool, Tool::Plant(_)) => PLANT,
                Some(Err(_)) => -1, // Preserve the observed binding during a nested click.
                _ => REMOVE,
            },
        }
    }

    fn retire(&mut self, owner: i64) {
        self.external.retain(|_, token| *token != owner);
        if self.external_pick == Some(owner) {
            self.external_pick = None;
            self.pickaxe.set_single(false);
        }
    }
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.ToolBindings")]
fn bind<'a>(
    java: &mut Java<'_, 'a>,
    player: JObject<'a>,
    item: String,
    action: i32,
    owner: i64,
) -> fabric::Result<bool> {
    if owner == 0
        || !(REMOVE..=PICK_CUSTOM).contains(&action)
        || item.is_empty() != (action >= PICK_OFF)
    {
        return Ok(false);
    }
    let result = with_java_player(java, &player, |source| {
        let Some(id) = source.player_id()? else {
            return Ok(false);
        };
        if !item.is_empty()
            && (source.items()?.id(&item).is_none() || source.blocks()?.id(&item).is_some())
        {
            return Ok(false);
        }
        let actor = local_session::for_actor(id);
        let Ok(mut current) = actor.try_borrow_mut() else {
            return Ok(false);
        };
        let wands = current.tool_bindings();
        wands.prepare(source)?;
        wands.update(source, |tools| tools.install_binding(item, action, owner))?;
        Ok(true)
    })?;
    Ok(result.unwrap_or(false))
}

// GUI and command changes can replace each other. Never project a native
// brush as a Java tool. A session without configured tools still has the
// defaults installed by SessionManager.
#[fabric::java_export(class = "dev.rustfabric.worldedit.ToolBindings")]
fn lookup(identity: String, item: String, owner: i64) -> i32 {
    let Some(actor) = local_session::existing(&identity) else {
        return -1;
    };
    let Ok(mut current) = actor.try_borrow_mut() else {
        return -1;
    };
    let tools = current.tool_bindings();
    if tools.config.is_none() {
        return -1;
    }
    tools.public_binding(&item, owner)
}

/// Resolve the canonical key only on a public Java lookup of a native
/// tree tool. Command clicks keep their original Rust dispatch path.
#[fabric::java_export(class = "dev.rustfabric.worldedit.ToolBindings")]
fn tree(identity: String, item: String) -> String {
    if let Some(actor) = local_session::existing(&identity)
        && let Ok(mut current) = actor.try_borrow_mut()
        && let Some(binding) = current.tool_bindings().tools.get(&item)
        && let Ok(tool) = binding.try_borrow()
        && let Tool::Plant(key) = &*tool
    {
        return key.clone();
    }
    String::new()
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.ToolBindings")]
fn detach(identity: String, owner: i64) {
    if let Some(actor) = local_session::existing(&identity)
        && let Ok(mut current) = actor.try_borrow_mut()
    {
        current.tool_bindings().retire(owner);
    }
}

#[allow(clippy::too_many_arguments)]
#[fabric::java_method(class = "dev.rustfabric.worldedit.ToolInput", name = "dispatch")]
fn dispatch(
    java: &mut Java,
    player: &JObject<'_>,
    owner: i64,
    item: &str,
    x: i32,
    y: i32,
    z: i32,
    face: i32,
    right: bool,
) -> fabric::Result<bool> {
}

/// Resolve the listener in Java only after the actor borrow and the command
/// frame have ended. A user callback may bind another tool or execute commands.
pub(super) struct Pending {
    pub connection_epoch: u64,
    pub actor: Rc<RefCell<Actor>>,
    pub world: String,
    pub item: String,
    pub owner: i64,
    pub now: i64,
    pub previous: Option<(i64, bool)>,
}

impl Pending {
    pub fn run(
        self,
        player: &Player,
        at: Option<Point>,
        hit: Option<Direction>,
        right: bool,
    ) -> fabric::Result<bool> {
        let pos = at.unwrap_or_default();
        let consumed = player.with_java(|java, raw| {
            dispatch(
                java,
                raw.as_ref(),
                self.owner,
                &self.item,
                pos.x,
                pos.y,
                pos.z,
                hit.map_or(-1, Direction::ordinal),
                right,
            )
        })?;
        if let Ok(mut actor) = self.actor.try_borrow_mut() {
            actor.finish_input(
                self.connection_epoch,
                &self.world,
                self.previous,
                (self.now, consumed),
            );
        }
        Ok(consumed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_current_item_owner_receives_custom_actions() {
        let mut tools = Wands::default();
        let item = "minecraft:stick";
        tools.install_binding(item.into(), CUSTOM, 21);
        assert_eq!(tools.public_binding(item, 21), CUSTOM);
        assert_eq!(tools.public_binding(item, 22), REMOVE);
        assert_eq!(tools.items().filter(|&key| key == item).count(), 1);
        tools.install_binding(item.into(), CUSTOM, 22);
        tools.retire(21);
        assert_eq!(tools.public_binding(item, 22), CUSTOM);
        tools.bind(item.into(), Wand::Selection);
        assert_eq!(tools.public_binding(item, 22), SELECT);
        assert!(!tools.external.contains_key(item));
        tools.install_binding(item.into(), CUSTOM, 23);
        tools.bind("minecraft:bone".into(), Wand::Selection);
        assert_eq!(tools.public_binding(item, 23), REMOVE);
        tools.install_binding(item.into(), NAVIGATE, 24);
        assert_eq!(tools.public_binding(item, 24), NAVIGATE);
        assert!(tools.unbind(item));
        assert_eq!(tools.public_binding(item, 24), REMOVE);
    }

    #[test]
    fn tree_projection_survives_nesting_until_an_explicit_replacement() {
        let mut tools = Wands::default();
        let item = "minecraft:stick";
        let tree = Rc::new(RefCell::new(Tool::Plant("minecraft:oak".into())));
        tools.tools.insert(item.into(), Rc::clone(&tree));
        assert_eq!(tools.public_binding(item, 7), PLANT);
        {
            let _active = tree.borrow_mut();
            assert_eq!(tools.public_binding(item, 7), -1);
        }
        tools.retire(7);
        assert_eq!(tools.public_binding(item, 9), PLANT);
        tools.install_binding(item.into(), CUSTOM, 9);
        assert_eq!(tools.public_binding(item, 9), CUSTOM);
        assert!(!tools.tools.contains_key(item));
        tools.retire(9);
        assert_eq!(tools.public_binding(item, 9), REMOVE);
    }

    #[test]
    fn retirement_does_not_disable_a_replacement_pickaxe() {
        let mut tools = Wands::default();
        tools.install_binding(String::new(), PICK_CUSTOM, 1);
        assert_eq!(tools.items().count(), 6);
        tools.install_binding(String::new(), PICK_SINGLE, 2);
        tools.retire(1);
        assert_eq!(tools.public_binding("", 2), 1);
        tools.install_binding(String::new(), PICK_CUSTOM, 3);
        tools.retire(3);
        assert_eq!(tools.public_binding("", 3), 0);
    }
}
