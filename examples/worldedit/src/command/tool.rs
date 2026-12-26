// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Wand commands in SelectionCommands and ToolCommands. Players can change
//! the item bound to a wand. A request for another wand reuses that item.
use super::{
    Arguments, Call,
    feedback::{AQUA, PURPLE, rich},
};
use crate::{Error, Result};
use fabric::server::{chat::Click, commands::Context};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Wand {
    Selection,
    Navigation,
}

impl Wand {
    const fn default_item(self) -> &'static str {
        match self {
            Self::Selection => "minecraft:wooden_axe",
            Self::Navigation => "minecraft:compass",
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

#[derive(Debug)]
pub(crate) struct Wands {
    selection: Option<String>,
    navigation: Option<String>,
}

impl Default for Wands {
    fn default() -> Self {
        Self {
            selection: Some(Wand::Selection.default_item().into()),
            navigation: Some(Wand::Navigation.default_item().into()),
        }
    }
}

impl Wands {
    fn binding(&self, wand: Wand) -> Option<&str> {
        match wand {
            Wand::Selection => self.selection.as_deref(),
            Wand::Navigation => self.navigation.as_deref(),
        }
    }

    fn bind(&mut self, item: String, wand: Wand) {
        match wand {
            Wand::Selection => self.selection = Some(item),
            Wand::Navigation => self.navigation = Some(item),
        }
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
    let item = call
        .state
        .wands
        .binding(wand)
        .unwrap_or_else(|| wand.default_item());
    // CoreMcPlayer.giveItem delegates to Inventory.add. A full inventory
    // still binds the tool and prints the instructions, without a drop.
    call.source.give_item(item, 1)?;
    call.state.wands.bind(item.to_owned(), wand);
    call.info(wand.help())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_custom_wand_replaces_only_its_own_default() {
        let mut bindings = Wands::default();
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
