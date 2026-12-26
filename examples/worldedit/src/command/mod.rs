// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Piston-style command dispatch. Parameter parsing and user-visible failures
//! remain separate from the server-thread mutation and session code.
mod arguments;
mod catalog;
mod clipboard;
pub mod context;
mod feedback;
mod generation;
mod history;
mod region;
mod schematic;
mod selection;
pub(crate) mod tool;
mod utility;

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
    brigadier::Suggestions,
    commands::{self, Command, Context, Permission, Position},
};

struct Spec {
    literals: &'static [&'static str],
    permissions: &'static [&'static str],
    usage: &'static str,
    handler: Handler,
}

enum Handler {
    Run(fn(&mut Call, &mut Arguments) -> Result<()>),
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
    for spec in catalog::COMMANDS {
        let permission = match spec.permissions {
            [] => Permission::Public,
            [node] => Permission::Node(node),
            nodes => Permission::AnyOf(nodes),
        };
        let command = Command::new(spec.literals[0], execute)
            .aliases(&spec.literals[1..])
            .requires(permission)
            .complete(complete);
        if let Err(error) = commands::register(command) {
            eprintln!("WorldEdit command registration failed: {error}");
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
    let Some(mut spec) = lookup(literal) else {
        return Ok(0);
    };
    let mut command = std::borrow::Cow::Borrowed(literal);
    let mut tail = input;
    let run = loop {
        let children = match spec.handler {
            Handler::Run(run) => break run,
            Handler::Group(children) => children,
        };
        let (child, rest) = tail
            .trim_start()
            .split_once(' ')
            .unwrap_or((tail.trim(), ""));
        let Some(next) = children.iter().find(|s| s.literals.contains(&child)) else {
            let options = spec.usage.trim_matches(['<', '>']).replace('|', ", ");
            let reason = if child.is_empty() {
                "No sub-command provided.".into()
            } else {
                format!("Invalid sub-command '{child}'.")
            };
            feedback::send_error(
                source,
                &command,
                spec.usage,
                Error::usage(format!("{reason} Options: {options}")),
            )?;
            return Ok(0);
        };
        if !next.permitted(source)? {
            source.reply(
                "You are not permitted to do that. Are you in the right mode?",
                feedback::RED,
            )?;
            return Ok(0);
        }
        command.to_mut().push(' ');
        command.to_mut().push_str(child);
        tail = rest;
        spec = next;
    };
    let player = source.player_id()?;
    let session = local_session::for_actor(player.clone().unwrap_or_default(), source.dimension()?);
    let Ok(mut state) = session.try_borrow_mut() else {
        source.reply("An operation is already in progress.", feedback::RED)?;
        return Ok(0);
    };
    let pos = source.position()?;
    let mut call = Call {
        source,
        state: &mut state,
        pos,
        is_player: player.is_some(),
        literal: spec.literals[0],
    };
    let mut args = Arguments::parse(tail, spec.usage);
    if let Err(error) = run(&mut call, &mut args) {
        feedback::send_error(source, &command, spec.usage, error)?;
    }
    // WorldEdit's CoreMcCommandWrapper does not propagate command-specific counts.
    Ok(0)
}

fn complete(source: &mut Context, literal: &str, input: &str) -> fabric::Result<Suggestions> {
    let choices = suggest(source, literal, input)?;
    let start = input.rfind([' ', ',']).map_or(0, |last| last + 1);
    Ok(Suggestions::replace(start, choices))
}

fn suggest(source: &mut Context, literal: &str, input: &str) -> fabric::Result<Vec<String>> {
    let Some(mut spec) = lookup(literal) else {
        return Ok(Vec::new());
    };
    let mut input = input;
    while let Handler::Group(children) = spec.handler {
        let Some((child, rest)) = input.split_once(' ') else {
            let mut names = Vec::new();
            for child in children {
                if child.permitted(source)? {
                    names.extend(
                        child
                            .literals
                            .iter()
                            .filter(|s| s.starts_with(input))
                            .map(|s| s.to_string()),
                    );
                }
            }
            return Ok(names);
        };
        let Some(next) = children.iter().find(|s| s.literals.contains(&child)) else {
            return Ok(Vec::new());
        };
        if !next.permitted(source)? {
            return Ok(Vec::new());
        }
        spec = next;
        input = rest;
    }
    let token = input.rsplit([' ', ',']).next().unwrap_or_default();
    let prefix = token.to_lowercase();
    let collect = |words: &[&str]| {
        words
            .iter()
            .filter(|word| word.starts_with(&prefix))
            .map(|s| s.to_string())
            .collect()
    };
    if token.starts_with('-') {
        let mut flags = Vec::new();
        for group in spec.usage.split("[-").skip(1) {
            for c in group.chars().take_while(char::is_ascii_lowercase) {
                let opt = format!("-{c}");
                if opt.starts_with(&prefix) {
                    flags.push(opt);
                }
            }
        }
        return Ok(flags);
    }
    Ok(match spec.literals[0] {
        "save" | "load"
            if spec.usage.contains("[format]")
                && input.split_whitespace().filter(|s| *s != "-f").count() > 1 =>
        {
            schematic::suggest_format(&prefix)
        }
        "load" | "delete" if spec.usage.contains("<schematic>") => {
            schematic::suggest(source, &prefix)
        }
        "/sel" => collect(&[
            "cuboid",
            "extend",
            "poly",
            "ellipsoid",
            "sphere",
            "cyl",
            "convex",
        ]),
        "/expand" | "/contract" | "/shift" if input.contains(' ') => collect(&[
            "north", "east", "south", "west", "up", "down", "me", "left", "right", "back",
            "forward",
        ]),
        _ if spec.usage.contains("pattern")
            || spec.usage.contains("mask")
            || spec.usage.contains("<to>") =>
        {
            let mut entries = Vec::new();
            for key in source.blocks()?.keys() {
                let candidate = if prefix.contains(':') {
                    key
                } else {
                    key.strip_prefix("minecraft:").unwrap_or(key)
                };
                if candidate.starts_with(&prefix) {
                    entries.push(candidate.to_owned());
                }
            }
            entries
        }
        _ => Vec::new(),
    })
}

/// One synchronous call with exclusive access to its actor's LocalSession.
struct Call<'a, 'env, 'local> {
    source: &'a mut Context<'env, 'local>,
    state: &'a mut LocalSession,
    pos: Position,
    is_player: bool,
    literal: &'static str,
}

impl Call<'_, '_, '_> {
    fn info(&mut self, text: impl AsRef<str>) -> Result<()> {
        self.source.reply(text.as_ref(), feedback::PURPLE)?;
        Ok(())
    }
    fn origin(&self) -> Result<Point> {
        if self.state.use_primary {
            self.state
                .selector
                .primary
                .ok_or_else(|| Error::message("Make a region selection first."))
        } else {
            Ok(Point::floor(self.pos))
        }
    }
    fn region(&self) -> Result<CuboidRegion> {
        self.state.selector.region()
    }
    fn pattern(&mut self, args: &mut Arguments) -> Result<Pattern> {
        Pattern::parse(
            &mut self.state.blocks,
            self.source,
            args.required("<pattern>")?,
            "<pattern>",
        )
    }
    fn block(&mut self, input: &str) -> Result<StateId> {
        self.state.blocks.state(self.source, input, "<pattern>")
    }
    fn mask(&mut self, input: &str, arg: &str) -> Result<Mask> {
        Mask::parse(&mut self.state.blocks, self.source, input, arg)
    }
    fn edit(&mut self, action: impl FnOnce(&mut EditSession) -> Result<()>) -> Result<usize> {
        EditSession::run(self.source, self.state, self.pos, action)
    }
}
