// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Piston-style command dispatch. Parameter parsing and user-visible failures
//! remain separate from the server-thread mutation and session code.
mod arguments;
mod catalog;
mod clipboard;
mod feedback;
mod generation;
mod history;
mod region;
mod selection;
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
    commands::{self, Command, Context, Position},
};

struct Spec {
    literals: &'static [&'static str],
    permission: &'static str,
    usage: &'static str,
    run: fn(&mut Call, &mut Arguments) -> Result<()>,
}

fn lookup(literal: &str) -> Option<&'static Spec> {
    catalog::COMMANDS
        .iter()
        .find(|s| s.literals.contains(&literal))
}

pub(crate) fn install() {
    for spec in catalog::COMMANDS {
        for literal in spec.literals {
            let command = Command::new(literal, execute).suggestions(suggest);
            let command = if spec.permission.is_empty() {
                command.public()
            } else {
                command.permission(spec.permission)
            };
            if let Err(error) = commands::register(command) {
                eprintln!("WorldEdit command registration failed: {error}");
            }
        }
    }
}

fn execute(source: &mut Context, literal: &str, input: &str) -> fabric::Result<i32> {
    let Some(spec) = lookup(literal) else {
        return Ok(0);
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
    let mut args = Arguments::parse(input, spec.usage);
    if let Err(error) = (spec.run)(&mut call, &mut args) {
        feedback::send_error(source, literal, spec.usage, error)?;
    }
    // WorldEdit's CoreMcCommandWrapper does not propagate command-specific counts.
    Ok(0)
}

fn suggest(source: &mut Context, literal: &str, input: &str) -> fabric::Result<Vec<String>> {
    let Some(spec) = lookup(literal) else {
        return Ok(Vec::new());
    };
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
