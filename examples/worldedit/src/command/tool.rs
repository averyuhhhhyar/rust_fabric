// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Wand commands in SelectionCommands and ToolCommands. Players can change
//! the item bound to a wand. A request for another wand reuses that item.
mod binding;
pub(super) mod brush;
mod cycle;
mod flood;
mod info;
mod lrbuild;
pub(super) mod pickaxe;
mod repl;
mod stack;
mod trees;
use super::{
    Arguments, Call,
    feedback::{AQUA, GOLD, GRAY, PURPLE, rich},
};
use crate::settings::{self, Settings};
use crate::{Error, Result, math::BlockVector3 as Point};
use fabric::{
    event::HeldItems,
    minecraft::{BlockPos, Direction, InteractionResult, Player},
    server::{
        chat::Click,
        commands::{self, Context},
        player::Hand,
    },
};
use std::{
    collections::{BTreeMap, HashMap},
    rc::Rc,
};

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

#[derive(Debug, Default)]
struct Trace {
    range: Option<u32>,
    mask: Option<crate::function::Mask>,
}

impl Trace {
    fn target(&mut self, call: &mut Call) -> Result<Point> {
        use super::target_block::{self, Target};
        target_block::trace_to(
            call,
            Target::Existing,
            self.range.unwrap_or(500),
            self.mask.as_mut(),
            self.range.is_some(),
        )?
        .ok_or_else(|| Error::message("No block in sight!"))
    }
}

#[derive(Debug)]
enum Tool {
    Info,
    Plant(String),
    RemoveTree,
    Build(Trace, Box<lrbuild::Build>),
    Cycle(cycle::Selection),
    Distance(Trace),
    Replace(repl::Replacer),
    Stack(i32, crate::function::Mask),
    Flood(crate::function::Pattern, i32),
}
impl Tool {
    fn permission(&self) -> &'static str {
        match self {
            Self::Distance(_) => "worldedit:selection.pos",
            Self::Replace(_) => "worldedit:tool.replacer",
            Self::Cycle(_) => "worldedit:tool.data-cycler",
            Self::Build(..) => "worldedit:tool.lrbuild",
            Self::Plant(_) => "worldedit:tool.tree",
            Self::Info => "worldedit:tool.info",
            Self::RemoveTree => "worldedit:tool.deltree",
            Self::Stack(..) => "worldedit:tool.stack",
            Self::Flood(..) => "worldedit:tool.flood-fill",
        }
    }
    fn caption(&self) -> &'static str {
        match self {
            Self::Distance(_) => "Far wand tool",
            Self::Replace(_) => "Block replacer tool",
            Self::Cycle(_) => "Block data cycler tool",
            Self::Build(..) => "Long-range building tool",
            Self::Plant(_) => "Tree tool",
            Self::Info => "Info tool",
            Self::RemoveTree => "Floating tree remover tool",
            Self::Stack(..) => "Stack tool",
            Self::Flood(..) => "Block flood fill tool",
        }
    }
    fn act(
        &mut self,
        call: &mut Call,
        point: Option<Point>,
        right: bool,
        hit: Option<Direction>,
    ) -> Result<bool> {
        match self {
            Self::Distance(trace) => {
                let target = trace.target(call)?;
                if let Ok(message) = call.state.selector.set(right, target) {
                    call.source.reply(&message, PURPLE)?;
                }
                Ok(true)
            }
            Self::Cycle(selection) => {
                let Some(at) = point else { return Ok(false) };
                cycle::cycle(call, at, right, &mut selection.property)
            }
            Self::Build(trace, build) => {
                let at = trace.target(call)?;
                build.act(call, at, right)
            }
            Self::Plant(key) => {
                let (true, Some(at)) = (right, point) else {
                    return Ok(false);
                };
                trees::plant(call, at, key)
            }
            Self::Info => {
                let (true, Some(at)) = (right, point) else {
                    return Ok(false);
                };
                info::query(call, at)
            }
            Self::RemoveTree => {
                let (true, Some(at)) = (right, point) else {
                    return Ok(false);
                };
                trees::remove(call, at)
            }
            Self::Replace(replacer) => {
                let Some(at) = point else { return Ok(false) };
                replacer.act(call, at, right)
            }
            Self::Stack(range, mask) => {
                let Some(hit) = hit else { return Ok(false) };
                let Some(point) = point else { return Ok(false) };
                stack::apply(call, point, hit, *range, mask)
            }
            Self::Flood(pattern, radius) => {
                let (true, Some(point)) = (right, point) else {
                    return Ok(false);
                };
                flood::apply(call, point, *radius, pattern).map(|()| true)
            }
        }
    }
}

// A slot identifies a list within this mod. Java scopes it to the player,
// their play connection and their current level.
pub(super) static TOOLS: HeldItems<1> = HeldItems::new();

/// LocalSession remembers the preferred item of each wand independently.
/// Only one tool handles an item at a time. The most recent bind wins.
#[derive(Debug, Default)]
pub(crate) struct Wands {
    pickaxe: pickaxe::Pickaxe,
    external_pick: Option<i64>,
    external: BTreeMap<String, i64>,
    active: HashMap<String, Wand>,
    tools: HashMap<String, Rc<std::cell::RefCell<Tool>>>,
    brushes: HashMap<String, Rc<std::cell::RefCell<brush::Brush>>>,
    selection: Option<String>,
    navigation: Option<String>,
    config: Option<Rc<Settings>>,
}

/// Only durable item changes leave a command. A brush or trace tool
/// never becomes a persisted preference, even on a former wand item.
pub(super) struct WandChange {
    pub(super) item: String,
    pub(super) action: i32,
}

impl Wands {
    fn command_bind(&mut self, item: String, wand: Wand) -> WandChange {
        let action = match wand {
            Wand::Selection => binding::SELECT,
            Wand::Navigation => binding::NAVIGATE,
        };
        self.bind(item.clone(), wand);
        WandChange { item, action }
    }

    fn command_unbind(&mut self, item: String) -> (bool, Option<WandChange>) {
        let preferred = self.selection.as_deref() == Some(item.as_str())
            || self.navigation.as_deref() == Some(item.as_str());
        let removed = self.unbind(&item);
        let change = preferred.then_some(WandChange {
            item,
            action: binding::REMOVE,
        });
        (removed, change)
    }

    fn items(&self) -> impl Iterator<Item = &str> {
        self.active
            .keys()
            .chain(self.tools.keys())
            .chain(self.brushes.keys())
            .chain(self.external.keys())
            .map(String::as_str)
            .chain(self.pickaxe.items().iter().copied())
    }

    fn publish(&self, source: &mut Context) -> fabric::Result<()> {
        // A command can target another world. Keep the live click path
        // available while the player's override differs from this session.
        if let Some(actor) = source.player_id()?
            && let Some(world) = crate::local_session::world(&actor)
            && world.as_ref() != source.dimension()?
        {
            return source.forget_items(&TOOLS);
        }
        // Unknown keys or a foreign command level restore ordinary delivery.
        source.publish_items(&TOOLS, self.items())?;
        Ok(())
    }

    fn update<T>(
        &mut self,
        source: &mut Context,
        apply: impl FnOnce(&mut Self) -> T,
    ) -> fabric::Result<T> {
        // Retire the previous rule before changing membership. Even a
        // failed publication must leave the new binding reachable.
        source.forget_items(&TOOLS)?;
        let result = apply(self);
        // A superpickaxe toggle can precede lazy wand initialization.
        // Leave delivery open until the default items are known.
        if self.config.is_some() {
            self.publish(source)?;
        }
        Ok(result)
    }

    fn prepare(&mut self, source: &mut Context) -> fabric::Result<()> {
        let settings = settings::load(source)?;
        if self.config.is_some() {
            // Existing tool assignments survive /we reload. Refresh only
            // the settings used by live actions and future bindings.
            self.config = Some(settings);
        } else {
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
            self.tools.remove(&previous);
            self.brushes.remove(&previous);
            self.external.remove(&previous);
        }
        self.external.remove(&item);
        self.brushes.remove(&item);
        self.tools.remove(&item);
        self.active.insert(item, wand);
    }

    fn unbind(&mut self, item: &str) -> bool {
        let active = self.active.remove(item).is_some()
            || self.brushes.remove(item).is_some()
            || self.tools.remove(item).is_some()
            || self.external.remove(item).is_some();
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
    let wands = &mut *call.wands;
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
    let item = item.to_owned();
    let change = wands.update(call.source, |wands| wands.command_bind(item, wand))?;
    call.saved_change = Some(super::SavedChange::Wand(change));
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

fn check_range(call: &mut Call, radius: f64) -> Result<bool> {
    let max = settings::load(call.source)?.max_super_pickaxe_size;
    if radius <= f64::from(max) {
        return Ok(true);
    }
    use super::feedback::{RED, span};
    call.source.reply_styled(&[
        span("Maximum range is ", RED),
        span(&max.to_string(), RED),
        span(".", RED),
    ])?;
    Ok(false)
}

/// ToolCommands delegates all standalone forms through a deprecated wrapper.
/// The global aliases retain their replacement links even on an invalid item.
pub(super) fn bind(call: &mut Call, args: &mut Arguments) -> Result<()> {
    player(call)?;
    let tool = match call.literal {
        "info" => Some(Tool::Info),
        "tree" => Some(Tool::Plant(trees::tree(
            call,
            args.next().unwrap_or("tree"),
        )?)),
        "deltree" => Some(Tool::RemoveTree),
        "lrbuild" => {
            let primary = args.required("<primary>")?;
            let secondary = args.required("<secondary>")?;
            let build = lrbuild::Build {
                primary: call.parse_pattern(primary, "<primary>")?,
                secondary: call.parse_pattern(secondary, "<secondary>")?,
            };
            Some(Tool::Build(Trace::default(), Box::new(build)))
        }
        "cycler" => Some(Tool::Cycle(cycle::Selection::new())),
        "farwand" => Some(Tool::Distance(Trace::default())),
        "repl" => Some(Tool::Replace(repl::Replacer::Pattern(call.pattern(args)?))),
        "stacker" => {
            // Piston leaves an unconvertible optional argument for the
            // next converter. A lone block name specifies the stack mask.
            let range = args.optional_integer(10);
            let mask = call.mask_at(args.next().unwrap_or("!#existing"), "[mask]")?;
            Some(Tool::Stack(range, mask))
        }
        "floodfill" | "flood" => {
            let pattern = args.required("<pattern>")?;
            let range = args.required("<range>")?;
            let pattern = call.parse_pattern(pattern, "<pattern>")?;
            let radius = super::arguments::integer(range, "<range>")?;
            Some(Tool::Flood(pattern, radius))
        }
        _ => None,
    };
    args.finish()?;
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
    if let Some(Tool::Flood(_, radius)) = &tool
        && !check_range(call, f64::from(*radius))?
    {
        return Ok(());
    }
    let item = call
        .source
        .held_item(Hand::Main)?
        .unwrap_or_else(|| "minecraft:air".into());
    call.wands.prepare(call.source)?;
    if call.literal == "none" {
        let (removed, change) = call
            .wands
            .update(call.source, |wands| wands.command_unbind(item))?;
        call.saved_change = change.map(super::SavedChange::Wand);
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
    let mut describe = None;
    let caption = call.wands.update(call.source, |tools| {
        if let Some(tool) = tool {
            tools.external.remove(&item);
            tools.active.remove(&item);
            tools.brushes.remove(&item);
            let caption = tool.caption();
            let binding = Rc::new(std::cell::RefCell::new(tool));
            describe = Some(Rc::clone(&binding));
            tools.tools.insert(item, binding);
            caption
        } else {
            let wand = if call.literal == "navwand" {
                Wand::Navigation
            } else {
                Wand::Selection
            };
            call.saved_change = Some(super::SavedChange::Wand(tools.command_bind(item, wand)));
            if wand == Wand::Navigation {
                "Navigation wand"
            } else {
                "Selection wand"
            }
        }
    })?;
    call.source.reply_rich(&[
        rich(&format!("{caption} bound to "), PURPLE),
        rich(&name, PURPLE),
        rich(".", PURPLE),
    ])?;
    call.source.reply_rich(&[
        rich("Run ", GRAY),
        rich("/tool unbind", AQUA).click(Click::Suggest("/tool unbind")),
        rich(" while holding the item to unbind it.", GRAY),
    ])?;
    if let Some(binding) = describe
        && let Ok(tool) = binding.try_borrow()
        && let Tool::Build(_, build) = &*tool
    {
        build.describe(call)?;
    }
    Ok(())
}

pub(super) fn install() {
    use fabric::event::{AttackBlockCallback, UseBlockCallback, UseItemCallback};
    AttackBlockCallback::EVENT
        .server_side()
        .main_hand()
        .held_in(&TOOLS)
        .register_local(|player, _, _, pos, face| {
            click(player, Some(point(pos)?), false, Some(face))
        });
    UseBlockCallback::EVENT
        .server_side()
        .main_hand()
        .held_in(&TOOLS)
        .register_local(|player, _, _, hit| {
            // with_player borrows this event's Java environment. Resolve
            // both live views before handing off to the command callback.
            let at = point(&hit.block_pos()?)?;
            let face = hit.direction()?;
            click(player, Some(at), true, Some(face))
        });
    UseItemCallback::EVENT
        .server_side()
        .main_hand()
        .held_in(&TOOLS)
        .register_local(|player, _, _| click(player, None, true, None));
}

fn point(block: &BlockPos) -> fabric::Result<Point> {
    Ok(Point::new(block.x()?, block.y()?, block.z()?))
}

fn click(
    player: &Player,
    point: Option<Point>,
    right: bool,
    hit: Option<Direction>,
) -> fabric::Result<InteractionResult> {
    let mut pending = None;
    let consumed = commands::with_player(player, |source| {
        let Some(item) = source.held_item(Hand::Main)? else {
            return Ok(false);
        };
        let Some(player) = source.player_id()? else {
            return Ok(false);
        };
        let dimension = source.dimension()?;
        let session = crate::local_session::for_actor(player);
        let Ok(mut actor) = session.try_borrow_mut() else {
            return Ok(false);
        };
        let connection_epoch = actor.connection_epoch;
        let (state, wands) = actor.in_world(dimension);
        let initial = wands.config.is_none();
        wands.prepare(source)?;
        if initial {
            wands.publish(source)?;
        }
        let pick = (!right && point.is_some())
            .then(|| wands.pickaxe.held(&item))
            .flatten();
        if let Some(mode) = pick
            && wands.external_pick.is_none()
            && let Some(at) = point
            && source.has_permission(mode.permission())?
        {
            let pos = source.position()?;
            let now = source.game_time()?;
            let mut call = Call {
                source,
                state,
                wands,
                pos,
                is_player: true,
                has_world: true,
                literal: "superpickaxe",
                child_command: true,
                saved_change: None,
            };
            let handled = match mode.act(&mut call, at) {
                Ok(value) => value,
                Err(error) => {
                    super::feedback::send_error(call.source, "superpickaxe", "", error)?;
                    true
                }
            };
            state.trace.finish(source)?;
            state.last_interaction = Some((now, handled));
            return Ok(handled);
        }
        let external = pick
            .and(wands.external_pick)
            .or_else(|| wands.external.get(&item).copied());
        if let Some(owner) = external {
            let now = source.game_time()?;
            if point.is_none()
                && let Some(previous) = duplicate(state.last_interaction, now)
            {
                return Ok(previous);
            }
            pending = Some(binding::Pending {
                connection_epoch,
                actor: Rc::clone(&session),
                world: source.dimension()?,
                item,
                owner,
                now,
                previous: state.last_interaction,
            });
            return Ok(false);
        }
        let wand = wands.active.get(&item).copied();
        let tool = wands.tools.get(&item).cloned();
        let brush = wands.brushes.get(&item).cloned();
        if wand.is_none() && tool.is_none() && (!right || brush.is_none()) {
            // After a disconnect, reload or level switch Java admits the
            // first unrelated click. Reinstall the current session's list.
            if !initial && brush.is_none() && wands.pickaxe.held(&item).is_none() {
                wands.publish(source)?;
            }
            return Ok(false);
        }
        let now = source.game_time()?;
        // A block interaction may be followed by an item event for the same
        // click. CoreMcWorldEdit coalesces this duplicate for one tick.
        if point.is_none()
            && let Some(previous) = duplicate(state.last_interaction, now)
        {
            return Ok(previous);
        }
        let preview = super::draw::preview(state);
        let revision = super::cui::preview(state);
        let handled = match (wand, tool) {
            (None, Some(tool)) => {
                let Ok(mut tool) = tool.try_borrow_mut() else {
                    return Ok(false);
                };
                if !source.has_permission(tool.permission())? {
                    return Ok(false);
                }
                let pos = source.position()?;
                let mut call = Call {
                    source,
                    state,
                    wands,
                    pos,
                    is_player: true,
                    has_world: true,
                    literal: "tool",
                    child_command: true,
                    saved_change: None,
                };
                match tool.act(&mut call, point, right, hit) {
                    Ok(handled) => handled,
                    Err(error) => {
                        super::feedback::send_error(call.source, "tool", "", error)?;
                        true
                    }
                }
            }
            (None, None) => {
                let Some(brush) = brush else { return Ok(false) };
                let Ok(mut brush) = brush.try_borrow_mut() else {
                    return Ok(false);
                };
                let pos = source.position()?;
                let mut call = Call {
                    source,
                    state,
                    wands,
                    pos,
                    is_player: true,
                    has_world: true,
                    literal: "brush",
                    child_command: true,
                    saved_change: None,
                };
                match brush.act(&mut call) {
                    Ok(result) => result,
                    Err(error) => {
                        super::feedback::send_error(call.source, "brush", "", error)?;
                        true
                    }
                }
            }
            (Some(wand @ Wand::Selection), _) => {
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
            (Some(Wand::Navigation), _) => {
                let permission = if right {
                    "worldedit:navigation.thru.tool"
                } else {
                    "worldedit:navigation.jumpto.tool"
                };
                let distance = wands.config().navigation_distance;
                if distance == 0 || !source.has_permission(permission)? {
                    return Ok(false);
                }
                let pos = source.position()?;
                let mut call = Call {
                    source,
                    state,
                    wands,
                    pos,
                    is_player: true,
                    has_world: true,
                    literal: "navwand",
                    child_command: false,
                    saved_change: None,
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
        if !super::cui::changed(source, state, revision)? {
            super::draw::changed(source, state, preview)?;
        }
        state.trace.finish(source)?;
        state.last_interaction = Some((now, handled));
        Ok(handled)
    })?;
    let handled = if let Some(input) = pending {
        input.run(player, point, hit, right)?
    } else {
        consumed == Some(true)
    };
    Ok(if handled {
        InteractionResult::Success
    } else {
        InteractionResult::Pass
    })
}

fn duplicate(last: Option<(i64, bool)>, now: i64) -> Option<bool> {
    let (tick, consumed) = last?;
    (0..=1)
        .contains(&now.wrapping_sub(tick))
        .then_some(consumed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_command_wand_changes_are_published() {
        let mut wands = Wands::default();
        let held = "minecraft:blaze_rod";
        assert!(wands.command_unbind(held.into()).1.is_none());
        let selection = wands.command_bind(held.into(), Wand::Selection);
        assert_eq!((selection.action, selection.item.as_str()), (1, held));
        let navigation = wands.command_bind("minecraft:stick".into(), Wand::Navigation);
        assert_eq!(navigation.action, 2);
        let (removed, action) = wands.command_unbind(held.into());
        assert!(removed);
        let change = action.unwrap();
        assert_eq!((change.action, change.item.as_str()), (0, held));
        assert_eq!(wands.binding(Wand::Navigation), Some("minecraft:stick"));
        assert!(wands.command_unbind(held.into()).1.is_none());
    }

    #[test]
    fn duplicate_item_events_keep_success_and_pass_distinct() {
        assert_eq!(duplicate(None, 17), None);
        assert_eq!(duplicate(Some((17, false)), 17), Some(false));
        assert_eq!(duplicate(Some((17, true)), 18), Some(true));
        assert_eq!(duplicate(Some((17, true)), 19), None);
        assert_eq!(duplicate(Some((17, false)), 16), None);
        assert_eq!(duplicate(Some((i64::MAX, false)), i64::MIN), Some(false));
    }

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
    fn tool_keys_follow_active_bindings_and_ignore_preferred_items() {
        let mut wands = configured();
        let mut keys = wands.items().collect::<Vec<_>>();
        keys.sort_unstable();
        assert_eq!(keys, ["minecraft:compass", "minecraft:wooden_axe"]);
        wands.bind("minecraft:stick".into(), Wand::Selection);
        wands.bind("minecraft:stick".into(), Wand::Navigation);
        assert!(wands.items().eq(["minecraft:stick"]));
        assert!(wands.unbind("minecraft:stick"));
        assert!(wands.items().next().is_none());
        let tool = Rc::new(std::cell::RefCell::new(Tool::Info));
        wands
            .tools
            .insert("minecraft:feather".into(), Rc::clone(&tool));
        let live = tool.borrow_mut();
        assert!(wands.items().eq(["minecraft:feather"]));
        assert!(wands.unbind("minecraft:feather"));
        assert!(wands.items().next().is_none());
        assert_eq!(live.permission(), "worldedit:tool.info");
    }

    #[test]
    fn tools_follow_one_actor_across_worlds_but_not_server_restarts() {
        use crate::local_session::{clear, for_actor};
        clear();
        let actor = for_actor("a".into());
        let mut current = actor.borrow_mut();
        let (world, tools) = current.in_world("nether".into());
        world.last_interaction = Some((24, true));
        tools.bind("minecraft:feather".into(), Wand::Selection);
        let (world, tools) = current.in_world("overworld".into());
        assert_eq!(world.last_interaction, None);
        assert_eq!(tools.binding(Wand::Selection), Some("minecraft:feather"));
        assert!(tools.unbind("minecraft:feather"));
        let (world, tools) = current.in_world("nether".into());
        assert_eq!(world.last_interaction, Some((24, true)));
        assert!(tools.binding(Wand::Selection).is_none());
        tools.bind("minecraft:stick".into(), Wand::Navigation);
        drop(current);
        let navigation = |id: &str| {
            let actor = for_actor(id.into());
            let mut current = actor.borrow_mut();
            current
                .in_world("overworld".into())
                .1
                .binding(Wand::Navigation)
                .map(str::to_owned)
        };
        assert_eq!(navigation("a").as_deref(), Some("minecraft:stick"));
        assert!(navigation("b").is_none());
        clear();
        assert!(navigation("a").is_none());
        clear();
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
