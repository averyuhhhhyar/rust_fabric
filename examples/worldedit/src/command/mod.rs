// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Piston-style command dispatch. Parameter parsing and user-visible failures
//! remain separate from the server-thread mutation and session code.
mod arguments;
mod biomes;
mod calculate;
mod catalog;
pub(crate) mod chunks;
mod clipboard;
mod completion;
pub mod context;
pub(crate) mod cui;
pub(crate) mod distribution;
mod draw;
mod entities;
mod feature;
mod feedback;
mod formula;
mod generation;
mod help;
mod history;
mod layers;
mod liquid;
mod navigation;
mod nearby;
mod observe;
mod pagination;
mod performance;
mod platform;
mod regen;
mod region;
mod registry;
mod registry_order;
mod report;
mod schematic;
mod scripting;
mod search;
pub(crate) use search::description_keys;
mod selection;
mod smooth;
mod snapshot;
pub(crate) mod spatial;
mod target_block;
pub(crate) mod tool;
pub(crate) mod trace;
mod update;
mod utility;
mod weather;
mod world;

use crate::{
    Error, Result,
    edit_session::EditSession,
    function::{Mask, Pattern},
    local_session::{self, LocalSession},
    math::BlockVector3 as Point,
    regions::CuboidRegion,
};
use arguments::Arguments;
use fabric::server::{
    blocks::StateId,
    commands::{self, Command, Context, Permission, Position},
};

struct Spec {
    literals: &'static [&'static str],
    permissions: &'static [&'static str],
    usage: &'static str,
    flags: arguments::FlagRules,
    handler: Handler,
}

#[derive(Clone, Copy)]
enum Runner {
    Parsed(fn(&mut Call, &mut Arguments) -> Result<()>),
    Ordered(
        for<'a> fn(
            &mut Call,
            &mut dyn Iterator<Item = &'a str>,
            arguments::FlagRules,
        ) -> Result<()>,
    ),
}

enum Handler {
    Run(Runner),
    Group(&'static [Spec]),
}

impl Spec {
    fn permitted(&self, source: &mut Context) -> fabric::Result<bool> {
        if self.permissions.is_empty() {
            return Ok(true);
        }
        for node in self.permissions {
            if source.has_permission(node)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

fn lookup(literal: &str) -> Option<&'static Spec> {
    catalog::COMMANDS
        .iter()
        .find(|s| s.literals.contains(&literal))
}

pub(crate) fn install() {
    tool::install();
    cui::install();
    calculate::install();
    for spec in catalog::COMMANDS {
        let permission = match spec.permissions {
            [] => Permission::Public,
            [node] => Permission::Node(node),
            nodes => Permission::AnyOf(nodes),
        };
        let command = Command::new(spec.literals[0], observe::execute)
            .aliases(&spec.literals[1..])
            .requires(permission)
            .complete(completion::complete);
        if let Err(error) = commands::register(command) {
            eprintln!("RustEdit command registration failed: {error}");
        }
    }
}

fn execute(source: &mut Context, literal: &str, input: &str) -> fabric::Result<i32> {
    // CoreMcCommandWrapper forwards the full outer input to Piston.
    // An /execute redirect starts with the vanilla literal, which Piston
    // does not handle. Never apply an edit in that case.
    if source.redirected() {
        return Ok(0);
    }
    let player = source.player_id()?;
    if literal != "/world"
        && let Some(key) = local_session::world(player.as_deref().unwrap_or_default())
    {
        if let Some(result) = source.with_level(&key, |scope| {
            execute_in(scope, literal, input, player, true)
        })? {
            return Ok(result);
        }
        source.reply(NEED_WORLD, feedback::ERROR)?;
        return Ok(0);
    }
    execute_in(source, literal, input, player, false)
}

fn limit(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let config = crate::settings::load(call.source)?;
    let value = args
        .next()
        .map(|raw| arguments::integer(raw, "[limit]").map(|n| n.max(-1)))
        .transpose()?;
    args.finish()?;
    let limit = value.unwrap_or(config.default_change_limit);
    let max = config.max_change_limit;
    let (prefix, value, color) = if max >= 0
        && limit > max
        && !call.source.has_permission("worldedit:limit.unrestricted")?
    {
        ("Your maximum allowable limit is ", max, feedback::ERROR)
    } else {
        local_session::SessionLimit::Blocks.store(call.source, call.state, limit)?;
        ("Block change limit set to ", limit, feedback::PRIMARY)
    };
    call.source.reply_styled(&[
        feedback::span(prefix, color),
        feedback::span(&value.to_string(), color),
        feedback::span(".", color),
    ])?;
    Ok(())
}

const NEED_WORLD: &str = "You need to provide a world (Try //world)";

fn execute_in(
    source: &mut Context,
    literal: &str,
    input: &str,
    player: Option<String>,
    overridden: bool,
) -> fabric::Result<i32> {
    let Some(mut spec) = lookup(literal) else {
        return Ok(0);
    };
    if overridden && !spec.permitted(source)? {
        source.reply(
            "You are not permitted to do that. Are you in the right mode?",
            feedback::ERROR,
        )?;
        return Ok(0);
    }
    let mut command = std::borrow::Cow::Borrowed(literal);
    // Piston token boundaries differ from Brigadier for leading escapes,
    // repeated whitespace, and quotes inside a block pattern.
    let tokens = if input.is_empty() {
        Vec::new()
    } else {
        match crate::internal::command::parse(input, false) {
            Ok(args) => args,
            Err(err) => {
                const PREFIX: &str = "Argument parsing failed: ";
                if let Some(units) = err.surrogate_message(PREFIX) {
                    source.reply_utf16(&units, feedback::ERROR)?;
                } else {
                    source.reply_styled(&[
                        feedback::span(PREFIX, feedback::ERROR),
                        feedback::span(&err.to_string(), feedback::ERROR),
                    ])?;
                }
                return Ok(0);
            }
        }
    };
    let mut tokens = tokens.iter().map(|t| t.text.as_ref());
    let run = loop {
        let children = match spec.handler {
            Handler::Run(run) => break run,
            Handler::Group(children) => children,
        };
        let Some(child) = tokens.next() else {
            let options = spec.usage.trim_matches(['<', '>']).replace('|', ", ");
            feedback::send_error(
                source,
                &command,
                spec.usage,
                Error::usage(format!("No sub-command provided. Options: {options}")),
            )?;
            return Ok(0);
        };
        let Some(next) = children.iter().find(|s| s.literals.contains(&child)) else {
            feedback::send_error(
                source,
                &command,
                spec.usage,
                Error::InvalidSubcommand(child.to_owned()),
            )?;
            return Ok(0);
        };
        if !next.permitted(source)? {
            source.reply(
                "You are not permitted to do that. Are you in the right mode?",
                feedback::ERROR,
            )?;
            return Ok(0);
        }
        command.to_mut().push(' ');
        // Piston keeps the invoked root but prints canonical child names.
        command.to_mut().push_str(next.literals[0]);
        spec = next;
    };
    let dimension = source.dimension()?;
    let visible = match player.as_deref() {
        Some(id) => local_session::exchange::refresh(source, id)?,
        None => true,
    };
    let session = local_session::for_actor(player.clone().unwrap_or_default());
    let Ok(mut actor) = session.try_borrow_mut() else {
        source.reply("An operation is already in progress.", feedback::ERROR)?;
        return Ok(0);
    };
    let (state, wands) = actor.in_world(dimension);
    // A plugin can mutate its detached clipboard into an unsupported shape.
    // Hide the stale native snapshot, but allow replacement and unrelated edits.
    let hidden = if visible {
        None
    } else {
        state.clipboard.take()
    };
    let preference = state.preference.revision();
    // SessionManager forces a non-locatable actor back to position 1
    // on every command, including /toggleplace.
    if player.is_none() {
        state.set_place_at_pos1(true);
    }
    let preview = draw::preview(state);
    let revision = cui::preview(state);
    let pos = source.position()?;
    let mut call = Call {
        source,
        state,
        wands,
        pos,
        is_player: player.is_some(),
        has_world: player.is_some() || overridden,
        literal: spec.literals[0],
        child_command: command.contains(' '),
        saved_change: None,
    };
    let mut usage = spec.usage;
    let result = match run {
        Runner::Ordered(run) => run(&mut call, &mut tokens, spec.flags),
        Runner::Parsed(run) => {
            let parsed = match call.literal {
                "/registry" => Arguments::parse_list(tokens, spec.flags, Some(registry::name)),
                "searchitem" | "help" | "/help" => Arguments::parse_list(tokens, spec.flags, None),
                "cs" => Arguments::parse_variable(tokens, spec.flags, 2),
                ".s" => Arguments::parse_variable(tokens, spec.flags, 1),
                _ => Arguments::parse(tokens, spec.flags),
            };
            parsed.and_then(|mut args| {
                let result = run(&mut call, &mut args);
                usage = args.usage.unwrap_or(usage);
                result
            })
        }
    };
    let saved_change = call.saved_change;
    if hidden.is_some()
        && state.clipboard.is_none()
        && (result.is_err() || spec.literals[0] != "clearclipboard")
    {
        state.clipboard = hidden;
    }
    let notify = player
        .as_deref()
        .and_then(|key| local_session::exchange::changed(key, state.clipboard.as_ref()));
    // EditSession closes before the outer error handler. Successful
    // commands have already emitted their affected count here.
    // expand and contract notify CUI only after all direction groups
    // succeed. Earlier valid groups may still have changed the selector.
    let failed_resize = result.is_err() && matches!(spec.literals[0], "/expand" | "/contract");
    if !failed_resize
        && !matches!(spec.literals[0], "/drawsel" | "cui")
        && !cui::changed(source, state, revision)?
    {
        draw::changed(source, state, preview)?;
    }
    state.trace.finish(source)?;
    if let Err(error) = result {
        feedback::send_error(source, &command, usage, error)?;
    }
    // A player with no saved settings need not materialize a JVM session
    // until the first persisted change. Do not hold a borrow over callbacks.
    let preferences_changed = saved_change.is_some() || state.preference.revision() != preference;
    drop(actor);
    if let (Some(id), Some(generation)) = (player.as_deref(), notify) {
        local_session::exchange::publish(source, id, generation)?;
    }
    if preferences_changed && let Some(id) = player {
        source.with_level_java(|java, level| match saved_change {
            Some(SavedChange::Wand(change)) => crate::compat::lifecycle::wand_changed(
                java,
                level,
                &id,
                &change.item,
                change.action,
            ),
            Some(SavedChange::Script(name)) => {
                crate::compat::lifecycle::script_changed(java, level, &id, &name)
            }
            Some(SavedChange::Draw(enabled)) => {
                crate::compat::lifecycle::draw_changed(java, level, &id, enabled)
            }
            None => crate::compat::lifecycle::preference_changed(java, level, &id),
        })?;
    }
    // WorldEdit's CoreMcCommandWrapper does not propagate command-specific counts.
    Ok(0)
}

/// At most one durable change is published by a command.
enum SavedChange {
    Wand(tool::WandChange),
    Script(String),
    Draw(bool),
}

/// One synchronous call with exclusive access to its actor's LocalSession.
struct Call<'a, 'env, 'local> {
    source: &'a mut Context<'env, 'local>,
    state: &'a mut LocalSession,
    wands: &'a mut tool::Wands,
    pos: Position,
    is_player: bool,
    has_world: bool,
    literal: &'static str,
    child_command: bool,
    saved_change: Option<SavedChange>,
}

impl Call<'_, '_, '_> {
    fn info(&mut self, text: impl AsRef<str>) -> Result<()> {
        self.source.reply(text.as_ref(), feedback::PRIMARY)?;
        Ok(())
    }
    fn check_radius(&mut self, radius: impl Into<f64>) -> Result<()> {
        crate::settings::load(self.source)?.check_radius(radius.into())
    }

    fn origin(&self) -> Result<Point> {
        self.state
            .placement_position(self.is_player.then(|| Point::floor(self.pos)))
            .ok_or_else(|| Error::message("Make a region selection first."))
    }
    fn require_world(&self) -> Result<()> {
        self.has_world
            .then_some(())
            .ok_or_else(|| Error::message(NEED_WORLD))
    }
    fn selection(&self) -> Result<crate::regions::Selection> {
        self.require_world()?;
        self.state.selector.selection()
    }
    fn pattern(&mut self, args: &mut Arguments) -> Result<Pattern> {
        self.parse_pattern(args.required("<pattern>")?, "<pattern>")
    }

    fn parse_pattern(&mut self, input: &str, arg: &str) -> Result<Pattern> {
        Pattern::parse(
            &mut self.state.blocks,
            self.source,
            self.state.clipboard.as_ref(),
            input,
            arg,
            self.state.selector.placement_primary(),
        )
    }
    fn block(&mut self, input: &str) -> Result<StateId> {
        self.state.blocks.state(self.source, input, "<pattern>")
    }
    fn mask(&mut self, input: &str, arg: &str) -> Result<Mask> {
        Mask::parse(
            &mut self.state.blocks,
            self.source,
            input,
            arg,
            self.state.selector.placement_primary(),
        )
    }
    fn edit(&mut self, action: impl FnOnce(&mut EditSession) -> Result<()>) -> Result<usize> {
        self.require_world()?;
        self.prepare_mask()?;
        let policy = performance::write_policy(self.state.reorder, self.state.effects);
        self.source.with_block_updates(policy, |source| {
            Ok(EditSession::run(source, self.state, self.pos, action))
        })?
    }
}
