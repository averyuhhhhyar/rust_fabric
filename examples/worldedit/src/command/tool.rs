// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Wand commands in SelectionCommands and ToolCommands. Players can change
//! the item bound to a wand. A request for another wand reuses that item.
pub(super) mod brush;
use super::{
    Arguments, Call,
    feedback::{AQUA, GOLD, GRAY, PURPLE, rich},
};
use crate::settings::{self, Settings};
use crate::{Error, Result, math::BlockVector3 as Point};
use fabric::{
    minecraft::{BlockPos, InteractionResult, Player},
    server::{
        chat::Click,
        commands::{self, Context},
        player::Hand,
    },
};
use std::{collections::HashMap, rc::Rc};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Wand {
    Selection,
    Navigation,
}

impl Wand {
    fn default_item(self, settings: &Settings) -> &str {
        match self {
            Self::Selection => &settings.selection,
            Self::Navigation => &settings.navigation,
        }
    }

    const fn help(self) -> &'static str {
        match self {
            Self::Selection => "Left click: select pos #1; Right click: select pos #2",
            Self::Navigation => "Left click: jump to location; Right click: pass through walls",
        }
    }

    pub(crate) fn can_use(self, source: &mut Context) -> fabric::Result<bool> {
        match self {
            Self::Selection => source.has_permission("worldedit:selection.pos"),
            Self::Navigation => Ok(source.has_permission("worldedit:navigation.thru.tool")?
                || source.has_permission("worldedit:navigation.jumpto.tool")?),
        }
    }
}

/// LocalSession remembers the preferred item of each wand independently.
/// Only one tool handles an item at a time. The most recent bind wins.
#[derive(Debug, Default)]
pub(crate) struct Wands {
    active: HashMap<String, Wand>,
    brushes: HashMap<String, Rc<std::cell::RefCell<brush::Brush>>>,
    selection: Option<String>,
    navigation: Option<String>,
    config: Option<Rc<Settings>>,
}

impl Wands {
    fn prepare(&mut self, source: &mut Context) -> fabric::Result<()> {
        if self.config.is_none() {
            let settings = settings::load(source)?;
            let items = source.items()?;
            let blocks = source.blocks()?;
            self.defaults(settings, |key| {
                items.id(key).is_some() && blocks.id(key).is_none()
            });
        }
        Ok(())
    }

    fn defaults(&mut self, config: Rc<Settings>, valid: impl Fn(&str) -> bool) {
        for wand in [Wand::Selection, Wand::Navigation] {
            let key = wand.default_item(&config);
            if valid(key) {
                self.bind(key.to_owned(), wand);
            }
        }
        self.config = Some(config);
    }

    fn config(&self) -> &Settings {
        self.config
            .as_deref()
            .expect("wand defaults were initialized")
    }

    fn binding(&self, wand: Wand) -> Option<&str> {
        match wand {
            Wand::Selection => self.selection.as_deref(),
            Wand::Navigation => self.navigation.as_deref(),
        }
    }

    fn bind(&mut self, item: String, wand: Wand) {
        let slot = match wand {
            Wand::Selection => &mut self.selection,
            Wand::Navigation => &mut self.navigation,
        };
        if let Some(previous) = slot.replace(item.clone()) {
            self.active.remove(&previous);
            self.brushes.remove(&previous);
        }
        self.brushes.remove(&item);
        self.active.insert(item, wand);
    }

    fn unbind(&mut self, item: &str) -> bool {
        let active = self.active.remove(item).is_some() || self.brushes.remove(item).is_some();
        if self.selection.as_deref() == Some(item) {
            self.selection = None;
        } else if self.navigation.as_deref() == Some(item) {
            self.navigation = None;
        } else {
            return active;
        }
        true
    }
}

pub(super) fn player(call: &Call) -> Result<()> {
    if call.is_player {
        Ok(())
    } else {
        Err(Error::message("This command must be used with a player."))
    }
}

pub(super) fn wand(call: &mut Call, args: &mut Arguments) -> Result<()> {
    args.finish()?;
    player(call)?;
    let wand = if args.flag('n') {
        Wand::Navigation
    } else {
        Wand::Selection
    };
    if !wand.can_use(call.source)? {
        return Err(Error::message(
            "You are not permitted to do that. Are you in the right mode?",
        ));
    }
    let wands = &mut call.state.wands;
    wands.prepare(call.source)?;
    let item = wands
        .binding(wand)
        .unwrap_or_else(|| wand.default_item(wands.config()));
    if call.source.items()?.id(item).is_none() {
        return Err(Error::message("Wand item is mis-configured or disabled."));
    }
    // SelectionCommands.wand offers the item before attempting to bind
    // it. A full inventory does not disable a valid wand or drop an item.
    call.source.give_item(item, 1)?;
    if call.source.blocks()?.id(item).is_some() {
        let name = call
            .source
            .item_name(item)?
            .unwrap_or_else(|| item.to_owned());
        return Err(block_item_error(&name));
    }
    wands.bind(item.to_owned(), wand);
    call.info(wand.help())
}

fn block_item_error(name: &str) -> Error {
    Error::message(format!("Can't bind tool to {name}: Blocks can't be used."))
}

pub(super) fn toggle(call: &mut Call, args: &mut Arguments) -> Result<()> {
    args.finish()?;
    player(call)?;
    let command = |name| rich(name, AQUA).click(Click::Run(name));
    call.source.reply_rich(&[
        rich(
            "The selection wand is now a normal tool. You can disable it with ",
            PURPLE,
        ),
        command("/tool none"),
        rich(" and rebind it to any item with ", PURPLE),
        command("/tool selwand"),
        rich(" or get a new wand with ", PURPLE),
        command("//wand"),
        rich(".", PURPLE),
    ])?;
    Ok(())
}

/// ToolCommands delegates all standalone forms through a deprecated wrapper.
/// The global aliases retain their replacement links even on an invalid item.
pub(super) fn bind(call: &mut Call, args: &mut Arguments) -> Result<()> {
    player(call)?;
    if !call.child_command {
        let suggested = format!("/tool {}", call.literal);
        call.source.reply_rich(&[
            rich(
                "Global tool names cause conflicts and will be removed in WorldEdit 8. ",
                GOLD,
            ),
            rich("Please use ", GOLD),
            rich(&suggested, GOLD)
                .underlined()
                .click(Click::Suggest(&suggested)),
            rich(" instead.", GOLD),
        ])?;
    }
    args.finish()?;
    let item = call
        .source
        .held_item(Hand::Main)?
        .unwrap_or_else(|| "minecraft:air".into());
    call.state.wands.prepare(call.source)?;
    if call.literal == "none" {
        let removed = call.state.wands.unbind(&item);
        return call.info(if removed {
            "Tool unbound from your current item."
        } else {
            "Your current item is not bound."
        });
    }
    let name = call
        .source
        .held_name(Hand::Main)?
        .unwrap_or_else(|| "Air".into());
    if call.source.blocks()?.id(&item).is_some() {
        return Err(block_item_error(&name));
    }
    let (wand, caption) = if call.literal == "navwand" {
        (Wand::Navigation, "Navigation")
    } else {
        (Wand::Selection, "Selection")
    };
    call.state.wands.bind(item, wand);
    call.info(format!("{caption} wand bound to {name}."))?;
    call.source.reply_rich(&[
        rich("Run ", GRAY),
        rich("/tool unbind", AQUA).click(Click::Suggest("/tool unbind")),
        rich(" while holding the item to unbind it.", GRAY),
    ])?;
    Ok(())
}

pub(super) fn install() {
    use fabric::event::{AttackBlockCallback, UseBlockCallback, UseItemCallback};
    AttackBlockCallback::EVENT
        .server_side()
        .main_hand()
        .register_local(|player, _, _, pos, _| click(player, Some(point(pos)?), false));
    UseBlockCallback::EVENT
        .server_side()
        .main_hand()
        .register_local(|player, _, _, hit| click(player, Some(point(&hit.block_pos()?)?), true));
    UseItemCallback::EVENT
        .server_side()
        .main_hand()
        .register_local(|player, _, _| click(player, None, true));
}

fn point(block: &BlockPos) -> fabric::Result<Point> {
    Ok(Point::new(block.x()?, block.y()?, block.z()?))
}

fn click(player: &Player, point: Option<Point>, right: bool) -> fabric::Result<InteractionResult> {
    let consumed = commands::with_player(player, |source| {
        let Some(item) = source.held_item(Hand::Main)? else {
            return Ok(false);
        };
        let Some(player) = source.player_id()? else {
            return Ok(false);
        };
        let session = crate::local_session::for_actor(player, source.dimension()?);
        let Ok(mut state) = session.try_borrow_mut() else {
            return Ok(false);
        };
        state.wands.prepare(source)?;
        let wand = state.wands.active.get(&item).copied();
        let brush = state.wands.brushes.get(&item).cloned();
        if wand.is_none() && (!right || brush.is_none()) {
            return Ok(false);
        }
        let now = source.game_time()?;
        // A block interaction may be followed by an item event for the same
        // click. CoreMcWorldEdit coalesces this duplicate for one tick.
        if point.is_none()
            && let Some((tick, previous)) = state.last_interaction
            && (0..=1).contains(&now.wrapping_sub(tick))
        {
            return Ok(previous);
        }
        let handled = match wand {
            None => {
                let Some(brush) = brush else { return Ok(false) };
                let Ok(mut brush) = brush.try_borrow_mut() else {
                    return Ok(false);
                };
                let pos = source.position()?;
                let mut call = Call {
                    source,
                    state: &mut state,
                    pos,
                    is_player: true,
                    has_world: true,
                    literal: "brush",
                    child_command: true,
                };
                match brush.act(&mut call) {
                    Ok(result) => result,
                    Err(error) => {
                        super::feedback::send_error(call.source, "brush", "", error)?;
                        true
                    }
                }
            }
            Some(wand @ Wand::Selection) => {
                if let Some(point) = point
                    && wand.can_use(source)?
                {
                    if let Ok(message) = state.selector.set(right, point) {
                        source.reply(&message, PURPLE)?;
                    }
                    true
                } else {
                    false
                }
            }
            Some(Wand::Navigation) => {
                let permission = if right {
                    "worldedit:navigation.thru.tool"
                } else {
                    "worldedit:navigation.jumpto.tool"
                };
                let distance = state.wands.config().navigation_distance;
                if distance == 0 || !source.has_permission(permission)? {
                    return Ok(false);
                }
                let pos = source.position()?;
                let mut call = Call {
                    source,
                    state: &mut state,
                    pos,
                    is_player: true,
                    has_world: true,
                    literal: "navwand",
                    child_command: false,
                };
                let result = if right {
                    super::navigation::thru(&mut call, distance.saturating_sub(10).max(1))
                } else {
                    super::navigation::jump(&mut call, distance)
                };
                if let Err(error) = result {
                    super::feedback::send_error(call.source, "navwand", "", error)?;
                }
                true
            }
        };
        state.last_interaction = Some((now, handled));
        Ok(handled)
    })?;
    Ok(if consumed == Some(true) {
        InteractionResult::Success
    } else {
        InteractionResult::Pass
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn configured() -> Wands {
        let mut wands = Wands::default();
        wands.defaults(Rc::default(), |_| true);
        wands
    }

    #[test]
    fn one_active_tool_per_item_and_distinct_preferred_bindings() {
        let mut wands = configured();
        wands.bind("minecraft:stick".into(), Wand::Selection);
        wands.bind("minecraft:stick".into(), Wand::Navigation);
        assert_eq!(wands.active.len(), 1);
        assert_eq!(wands.active["minecraft:stick"], Wand::Navigation);
        assert_eq!(wands.binding(Wand::Selection), Some("minecraft:stick"));
        assert!(wands.unbind("minecraft:stick"));
        assert_eq!(wands.binding(Wand::Selection), None);
        assert!(wands.active.is_empty());
        // LocalSession.setTool(item, null) clears selection first.
        assert_eq!(wands.binding(Wand::Navigation), Some("minecraft:stick"));
        assert!(wands.unbind("minecraft:stick"));
        assert!(!wands.unbind("minecraft:stick"));
    }

    #[test]
    fn invalid_defaults_are_never_activated() {
        let mut wands = Wands::default();
        let config = Settings {
            selection: "unknown:item".to_string(),
            navigation: "minecraft:stone".to_string(),
            ..Settings::default()
        };
        wands.defaults(Rc::new(config), |_| false);
        assert!(wands.active.is_empty());
        assert_eq!(wands.binding(Wand::Navigation), None);
        assert_eq!(Wand::Selection.default_item(wands.config()), "unknown:item");
    }

    #[test]
    fn rebinding_and_unbinding_do_not_leave_active_defaults() {
        let mut wands = configured();
        wands.bind("minecraft:stick".into(), Wand::Selection);
        assert!(!wands.active.contains_key("minecraft:wooden_axe"));
        assert_eq!(wands.active["minecraft:stick"], Wand::Selection);
        assert!(!wands.unbind("minecraft:dirt"));
        assert!(wands.unbind("minecraft:stick"));
        assert!(!wands.unbind("minecraft:stick"));
        assert!(wands.binding(Wand::Selection).is_none());
        assert_eq!(wands.active["minecraft:compass"], Wand::Navigation);
    }

    #[test]
    fn a_custom_wand_replaces_only_its_own_default() {
        let mut bindings = configured();
        assert_eq!(
            bindings.binding(Wand::Selection),
            Some("minecraft:wooden_axe")
        );
        bindings.bind("minecraft:stick".into(), Wand::Selection);
        assert_eq!(bindings.binding(Wand::Selection), Some("minecraft:stick"));
        assert_eq!(
            bindings.binding(Wand::Navigation),
            Some("minecraft:compass")
        );
    }
}
