// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! SchematicCommands. Read and replace the actor clipboard only after all
//! palette entries, dimensions and block entities have been validated.
use super::{
    Arguments, Call,
    arguments::integer,
    clipboard,
    feedback::{self, rich},
    pagination::Page,
};
use crate::{
    Error, Result,
    extent::schematic::{Sponge, storage::Folder},
};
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
    format_alias(name).ok_or_else(|| {
        Error::bad_value(
            "[format]",
            format!("Not a valid schematic format: {name}"),
            "any clipboard format",
        )
    })
}

fn format_alias(input: &str) -> Option<&'static str> {
    // ClipboardFormats.findByAlias trims Java String.trim() whitespace.
    let name = input.trim_matches(|c| c <= ' ').to_lowercase();
    FORMATS
        .iter()
        .find(|(_, aliases)| aliases.contains(&name.as_str()))
        .map(|(display, _)| *display)
}

pub(super) fn formats(call: &mut Call, args: &mut Arguments) -> Result<()> {
    args.finish()?;
    call.info("Available clipboard formats (Name: Lookup names)")?;
    for (name, aliases) in FORMATS {
        call.info(format!("{name}: {}", aliases.join(", ")))?;
    }
    Ok(())
}

/// Once a format binds, Piston advances past the final argument.
/// A bare converter can still suggest longer forms of that alias.
pub(super) fn formats_for_argument(prefix: &str) -> Vec<String> {
    if format_alias(prefix).is_some() {
        return Vec::new();
    }
    suggest_format(prefix)
}

fn suggest_format(prefix: &str) -> Vec<String> {
    let matches = crate::internal::command::longer_prefix(prefix);
    FORMATS
        .iter()
        .flat_map(|(_, aliases)| *aliases)
        .filter(|name| matches(name))
        .map(|name| name.to_string())
        .collect()
}

pub(super) fn present(source: &mut Context, name: &str) -> bool {
    Folder::open(source).is_ok_and(|folder| folder.validate_name(name).is_ok())
}

pub(super) fn suggest(source: &mut Context, prefix: &str) -> Vec<String> {
    Folder::open(source)
        .and_then(|folder| folder.suggestions(crate::internal::command::longer_prefix(prefix)))
        .unwrap_or_default()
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
        rich(name, feedback::ACCENT),
        rich(" loaded. Paste it with ", feedback::PRIMARY),
        rich("//paste", feedback::LINK).click(Click::Suggest("//paste")),
    ])?;
    Ok(())
}

pub(super) fn save(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let name = args.required("<filename>")?;
    let format = format_name(args.next())?;
    args.finish()?;
    let force = args.flag('f') && call.source.has_permission("worldedit:schematic.delete")?;
    let clip = clipboard::holder(call)?;
    let format = match format {
        "SPONGE_V2_SCHEMATIC" => Sponge::V2,
        "SPONGE_V3_SCHEMATIC" => Sponge::V3,
        _ => {
            // Read-only formats have no writer. Never create a placeholder
            // file or truncate a previous save for this error.
            use feedback::{ERROR, span};
            call.source.reply_styled(&[
                span("Failed to save schematic", ERROR),
                span(": ", ERROR),
                span("This format does not support saving", ERROR),
            ])?;
            return Ok(());
        }
    };
    let overwrite = Folder::open(call.source)?.save(
        name,
        force,
        format,
        &clip,
        call.source,
        &mut call.state.blocks,
    )?;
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
    let page = integer(args.option('p').unwrap_or("1"), "[-p <page>]")?;
    let (old, new) = (args.flag('d'), args.flag('n'));
    if old && new {
        return Err(Error::message("Cannot sort by oldest and newest."));
    }
    let mut files = Folder::open(call.source)?.list()?;
    if files.is_empty() {
        return call.info("No schematics found.");
    }
    if old || new {
        files.sort_by_key(|f| f.modified);
        if new {
            files.reverse();
        }
    } else {
        files.sort_by(|a, b| a.name.cmp(&b.name));
    }
    let Some(window) = Page::schematics(call, page, files.len())? else {
        return Ok(());
    };
    let entries = &files[window.range()];
    let commands = entries
        .iter()
        .map(|file| {
            format!(
                "/schem load {}",
                crate::internal::command::escape(&file.name)
            )
        })
        .collect::<Vec<_>>();
    let rows = entries.iter().zip(&commands).map(|(file, command)| {
        let format = match file.name.rsplit_once('.').map(|(_, suffix)| suffix) {
            Some("schematic") => "MCEDIT_SCHEMATIC",
            // The upstream extension set contains all three Sponge revisions.
            Some("schem") => "SPONGE_V3_SCHEMATIC",
            _ => "Unknown",
        };
        [
            rich("[L]", feedback::ACCENT)
                .click(Click::Run(command))
                .hover("Click to load", None),
            rich(" ", feedback::PRIMARY),
            rich(&file.name, feedback::ACCENT).hover(format, None),
        ]
    });
    let flag = if old {
        " -d"
    } else if new {
        " -n"
    } else {
        ""
    };
    window.reply(
        call,
        "Available schematics",
        &format!("//schem list -p %page%{flag}"),
        rows,
    )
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

#[cfg(test)]
mod completions {
    use super::*;
    #[test]
    fn bound_format_aliases_end_the_argument_even_with_longer_names() {
        for alias in ["sponge", "SPONGE", "mce", "schem", " sPonGe.2 "] {
            assert!(formats_for_argument(alias).is_empty());
            assert!(format_name(Some(alias)).is_ok());
        }
        assert_eq!(formats_for_argument("MC"), ["mcedit", "mce"]);
        assert_eq!(formats_for_argument("sche"), ["schematic", "schem"]);
        assert!(format_name(Some("mcedİt")).is_err());
    }

    #[test]
    fn piston_keeps_original_spelling_and_only_longer_aliases() {
        for prefix in ["sp", "SP", "ſp"] {
            assert_eq!(
                suggest_format(prefix),
                ["sponge.1", "sponge.2", "sponge.3", "sponge"]
            );
        }
        for prefix in ["sponge", "SPONGE"] {
            assert_eq!(suggest_format(prefix), ["sponge.1", "sponge.2", "sponge.3"]);
        }
        assert!(suggest_format("SPONGE.1").is_empty());
        assert_eq!(suggest_format("schem"), ["schematic"]);
    }
}
