// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! CraftScript command parsing and file lookup. This build does not run
//! scripts. Check metadata only, after both permission checks.
use super::{
    Arguments, Call, Error, Result,
    feedback::{RED, span},
    tool,
};
use crate::{
    extent::schematic::storage::allowed_characters, settings,
    util::io::file::more_paths::valid_relative_name,
};
use cap_std::{ambient_authority, fs::Dir};
use std::{
    io::{self, ErrorKind},
    path::Path,
};

fn node(name: &str) -> String {
    crate::platform::permissions::identifier(&format!("worldedit.scripting.execute.{name}"))
        .expect("static permission prefix has a namespace and a path")
}

// File lookup is metadata-only. Reject directory and leaf redirects,
// including when the configured subdirectory contains a nested path.
fn regular(root: &Path, relative: &str, name: &str) -> io::Result<bool> {
    let mut dir = Dir::open_ambient_dir(root, ambient_authority())?;
    let mut parts = name.split('/');
    let Some(file) = parts.next_back() else {
        return Ok(false);
    };
    for segment in std::iter::once("worldedit")
        .chain(relative.split('/'))
        .chain(parts)
    {
        if !dir.symlink_metadata(segment)?.is_dir() {
            return Ok(false);
        }
        dir = dir.open_dir(segment)?;
    }
    Ok(dir.symlink_metadata(file)?.is_file())
}

fn filename(name: &str) -> Result<String> {
    let mut filename = name.to_owned();
    if !name
        .rsplit_once('.')
        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("js"))
    {
        filename.push_str(".js");
    }
    if !valid_relative_name(&filename) || !allowed_characters(&filename) {
        return Err(Error::InvalidFilename(name.into()));
    }
    Ok(filename)
}

pub(super) fn lookup(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let requested = if call.literal == "cs" {
        Some(args.required("<filename>")?)
    } else {
        None
    };
    tool::player(call)?;
    let previous = call.state.last_script.as_deref();
    let name = requested.or(previous);
    if !call.source.has_permission(&node(name.unwrap_or("null")))? {
        return Err(Error::message(
            "You don't have permission to use that script.",
        ));
    }
    let name = name
        .ok_or_else(|| Error::message("Use /cs with a script name first."))?
        .to_owned();
    // ScriptingCommands updates the remembered filename before resolution.
    // Repeating even a failed lookup rechecks the specific permission.
    if requested.is_some() {
        call.state.last_script = Some(name.clone());
    }
    if name == "#" {
        return Err(Error::message("No file selected."));
    }
    let filename = filename(&name)?;
    let options = settings::load(call.source)?;
    if !valid_relative_name(&options.script_dir) {
        return Err(Error::message("Invalid CraftScript directory."));
    }
    let root = call.source.config_dir()?;
    let relative = &options.script_dir;
    match regular(&root, relative, &filename) {
        Err(e) if e.kind() == ErrorKind::NotFound => {
            let path = root.join("worldedit").join(relative).join(filename);
            call.source.reply_styled(&[
                span("Script does not exist: ", RED),
                span(&path.to_string_lossy(), RED),
            ])?;
            Ok(())
        }
        Ok(true) => Err(Error::message(
            "This build does not support CraftScript execution.",
        )),
        _ => Err(Error::InvalidFilename(name)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filename_rules_keep_metadata_under_the_script_directory() {
        assert_eq!(filename("sets/build").unwrap(), "sets/build.js");
        assert_eq!(filename("sets/build.JS").unwrap(), "sets/build.JS");
        assert_eq!(filename("test.txt").unwrap(), "test.txt.js");
        for name in [
            "../private",
            "/tmp/private",
            "C:/private",
            "name\\.cfg",
            "",
            ".hidden",
            "a/b/../c",
            "test:colon",
        ] {
            assert!(filename(name).is_err(), "{name:?}");
        }
    }
    #[test]
    fn lookup_never_creates_or_modifies_a_script() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(
            regular(root.path(), "craftscripts", "missing.js")
                .unwrap_err()
                .kind(),
            ErrorKind::NotFound
        );
        let path = root.path().join("worldedit/craftscripts");
        assert!(!path.exists());
        std::fs::create_dir_all(path.join("tools")).unwrap();
        let file = path.join("tools/example.js");
        std::fs::write(&file, []).unwrap();
        assert!(regular(root.path(), "craftscripts", "tools/example.js").unwrap());
        assert_eq!(std::fs::metadata(&file).unwrap().len(), 0);
    }

    #[test]
    fn file_permissions_preserve_hierarchy_and_escape_utf8() {
        assert_eq!(
            node("Me/Ä_1.JS"),
            "worldedit:scripting.execute.me/_c3_a4_5f1.js"
        );
        assert_ne!(node("a b"), node("a_20b"));
    }
}
