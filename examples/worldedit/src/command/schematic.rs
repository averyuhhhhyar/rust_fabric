// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! SchematicCommands. Read and replace the actor clipboard only after all
//! palette entries, dimensions and block entities have been validated.
use super::{
    Arguments, Call,
    arguments::integer,
    clipboard,
    feedback::{self, rich},
};
use crate::{Error, Result, extent::schematic::storage::Folder};
use fabric::server::{chat::Click, commands::Context};

const FORMATS: &[(&str, &[&str])] = &[
    ("MCEDIT_SCHEMATIC", &["mcedit", "mce", "schematic"]),
    ("SPONGE_V1_SCHEMATIC", &["sponge.1"]),
    ("SPONGE_V2_SCHEMATIC", &["sponge.2"]),
    ("SPONGE_V3_SCHEMATIC", &["sponge.3", "sponge", "schem"]),
];

fn format_name(name: Option<&str>) -> Result<&'static str> {
    if name == Some("") {
        return Err(Error::usage("Not enough arguments."));
    }
    let name = name.unwrap_or("sponge");
    FORMATS
        .iter()
        .find(|(_, aliases)| aliases.iter().any(|s| s.eq_ignore_ascii_case(name)))
        .map(|(display, _)| *display)
        .ok_or_else(|| {
            Error::bad_value(
                "[format]",
                format!("Not a valid schematic format: {name}"),
                "any clipboard format",
            )
        })
}

pub(super) fn formats(call: &mut Call, args: &mut Arguments) -> Result<()> {
    args.finish()?;
    call.info("Available clipboard formats (Name: Lookup names)")?;
    for (name, aliases) in FORMATS {
        call.info(format!("{name}: {}", aliases.join(", ")))?;
    }
    Ok(())
}

pub(super) fn suggest_format(prefix: &str) -> Vec<String> {
    FORMATS
        .iter()
        .flat_map(|(_, aliases)| *aliases)
        .filter(|name| name.starts_with(prefix))
        .map(|name| name.to_string())
        .collect()
}

pub(super) fn present(source: &mut Context, name: &str) -> bool {
    Folder::open(source).is_ok_and(|folder| folder.validate_name(name).is_ok())
}

pub(super) fn suggest(source: &mut Context, prefix: &str) -> Vec<String> {
    Folder::open(source)
        .and_then(|f| f.list())
        .unwrap_or_default()
        .into_iter()
        .map(|file| file.name)
        .filter(|name| name.starts_with(prefix))
        .collect()
}

pub(super) fn load(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let name = args.required("<schematic>")?;
    if name.is_empty() {
        return Err(Error::usage("Not enough arguments."));
    }
    let folder = Folder::open(call.source)?;
    if let Err(error) = format_name(args.next()).and_then(|_| args.finish()) {
        // Piston converts the required filename before an optional format.
        // Valid requests are checked once by Folder::load.
        folder.validate_name(name)?;
        return Err(error);
    }
    let clip = folder.load(name, call.source, &mut call.state.blocks)?;
    call.state.clipboard = Some(clip);
    call.source.reply_rich(&[
        rich(name, feedback::GOLD),
        rich(" loaded. Paste it with ", feedback::PURPLE),
        rich("//paste", feedback::AQUA).click(Click::Suggest("//paste")),
    ])?;
    Ok(())
}

pub(super) fn save(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let name = args.required("<filename>")?;
    let format = format_name(args.next())?;
    args.finish()?;
    if format != "SPONGE_V3_SCHEMATIC" {
        return Err(Error::message(format!(
            "Writing {format} is not supported."
        )));
    }
    let force = args.flag('f') && call.source.has_permission("worldedit:schematic.delete")?;
    let clip = clipboard::holder(call)?;
    let overwrite =
        Folder::open(call.source)?.save(name, force, &clip, call.source, &mut call.state.blocks)?;
    let status = if overwrite {
        " (overwriting previous file)."
    } else {
        "."
    };
    call.info(format!("{name} saved{status}"))
}

pub(super) fn delete(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let name = args.required("<schematic>")?;
    if name.is_empty() {
        return Err(Error::usage("Not enough arguments."));
    }
    args.finish()?;
    Folder::open(call.source)?.delete(name)?;
    call.info(format!("{name} has been deleted."))
}

pub(super) fn list(call: &mut Call, args: &mut Arguments) -> Result<()> {
    args.finish()?;
    let page = integer(args.option('p').unwrap_or("1"), "<page>")?;
    let (old, new) = (args.flag('d'), args.flag('n'));
    if old && new {
        return Err(Error::message("Cannot sort by oldest and newest."));
    }
    let mut files = Folder::open(call.source)?.list()?;
    if files.is_empty() {
        return Err(Error::message("No schematics found."));
    }
    if old || new {
        files.sort_by_key(|f| f.modified);
        if new {
            files.reverse();
        }
    } else {
        files.sort_by(|a, b| a.name.cmp(&b.name));
    }
    const PER_PAGE: usize = 8;
    let pages = files.len().div_ceil(PER_PAGE);
    if page < 1 || page as usize > pages {
        return Err(Error::message("An error occurred: Invalid page number"));
    }
    let mut lines = String::from("------------ Available schematics ------------");
    for file in files
        .iter()
        .skip((page as usize - 1) * PER_PAGE)
        .take(PER_PAGE)
    {
        lines.push_str("\n[L] ");
        lines.push_str(&file.name);
    }
    if pages > 1 {
        lines.push('\n');
        if page > 1 {
            lines.push_str("<<< ");
        }
        lines.push_str(&format!("Page {page} of {pages}"));
        if (page as usize) < pages {
            lines.push_str(" >>>");
        }
    }
    call.info(lines)
}

pub(super) fn share(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let _name = args.next();
    let destination = args.next();
    let format = args.next();
    args.finish()?;
    let explicit = destination.filter(|s| !s.eq_ignore_ascii_case("ehpaste"));
    format_name(format.or(explicit))?;
    clipboard::holder(call)?;
    // This isolated example never uploads local worlds to external services.
    Err(Error::message("Schematic sharing is disabled."))
}
