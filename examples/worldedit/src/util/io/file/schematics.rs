// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! The public schematic index lists every safe filename, including other
//! extensions. The command store additionally checks its supported formats.
use super::more_paths::{allowed_characters, valid_file_name, valid_relative_name};
use cap_std::{ambient_authority, fs::Dir};
use std::{io, path::Path};

const MAX_ENTRIES: usize = 4096;
const MAX_DEPTH: usize = 32;
const MAX_BYTES: usize = 1 << 20;

pub(crate) fn save_directory(raw: &str) -> Option<&str> {
    let name = raw.trim_start_matches("./").trim_end_matches('/');
    valid_relative_name(name).then_some(name)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.SchematicPaths")]
fn directory(raw: String) -> String {
    save_directory(&raw).unwrap_or_default().to_owned()
}

#[derive(Default)]
struct Index {
    visited: usize,
    names: String,
}

impl Index {
    fn scan(&mut self, dir: &Dir, prefix: &str, depth: usize) -> io::Result<()> {
        if depth > MAX_DEPTH {
            return Err(io::ErrorKind::InvalidData.into());
        }
        for entry in dir.entries()? {
            self.visited += 1;
            if self.visited > MAX_ENTRIES {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let entry = entry?;
            let Ok(part) = entry.file_name().into_string() else {
                continue;
            };
            let name = format!("{prefix}{part}");
            if !valid_relative_name(&name) {
                continue;
            }
            let kind = entry.file_type()?;
            if kind.is_dir() && allowed_characters(&part) {
                self.scan(&entry.open_dir()?, &format!("{name}/"), depth + 1)?;
            } else if kind.is_file() && valid_file_name(&name) {
                if self.names.len() + name.len() + 1 > MAX_BYTES {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                self.names.push_str(&name);
                self.names.push('\n');
            }
        }
        Ok(())
    }
}

/// One transfer per refresh, without metadata or file contents. A single
/// empty line signals a failed scan. A valid name can never contain a newline.
#[fabric::java_export(class = "dev.rustfabric.worldedit.SchematicPaths")]
fn entries(root: String) -> String {
    let path = Path::new(&root);
    let mut index = Index::default();
    if path.is_absolute()
        && path.symlink_metadata().is_ok_and(|m| m.is_dir())
        && Dir::open_ambient_dir(path, ambient_authority())
            .and_then(|dir| index.scan(&dir, "", 0))
            .is_ok()
    {
        index.names
    } else {
        "\n".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserve_exact_names_skip_links_and_reject_invalid_roots() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = Dir::open_ambient_dir(tmp.path(), ambient_authority()).unwrap();
        dir.create_dir("group with spaces").unwrap();
        for file in [
            "group with spaces/a.schem",
            "data.txt",
            ".secret.schematic",
            "no-extension",
            "unicode-😀.schem",
        ] {
            dir.write(file, b"").unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(tmp.path(), tmp.path().join("loop")).unwrap();
        let mut index = Index::default();
        index.scan(&dir, "", 0).unwrap();
        let mut names = index.names.lines().collect::<Vec<_>>();
        names.sort_unstable();
        assert_eq!(names, ["data.txt", "group with spaces/a.schem"]);
        assert_eq!(save_directory("./maps/🌲/"), Some("maps/🌲"));
        for invalid in ["", "../other", "/other", "a/../b", "bad\0root"] {
            assert_eq!(save_directory(invalid), None);
        }
    }

    #[test]
    fn failures_never_publish_a_partial_index() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = Dir::open_ambient_dir(tmp.path(), ambient_authority()).unwrap();
        dir.write("one.schem", b"").unwrap();
        let mut index = Index {
            visited: MAX_ENTRIES - 1,
            names: "x".repeat(MAX_BYTES - "one.schem\n".len()),
        };
        index.scan(&dir, "", 0).unwrap();
        assert_eq!(index.names.len(), MAX_BYTES);
        assert!(index.scan(&dir, "", 0).is_err());
        index.visited = 0;
        assert!(index.scan(&dir, "", 0).is_err());
        assert!(Index::default().scan(&dir, "", MAX_DEPTH + 1).is_err());
    }
}
