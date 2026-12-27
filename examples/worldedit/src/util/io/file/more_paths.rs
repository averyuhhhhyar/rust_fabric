// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Lexical helpers for WorldEdit paths. Filesystem access stays with the caller's
//! directory capability. A path passing these checks may still contain a symlink.

use std::{
    cmp::Reverse,
    ffi::OsStr,
    io,
    path::{Component, Path},
    time::SystemTime,
};

/// Iterate from the first component (the root for absolute paths) to the path
/// itself. An empty path contributes exactly one entry, as in Java's Path API.
pub fn iter_paths(path: &Path) -> impl DoubleEndedIterator<Item = &Path> {
    path.ancestors()
        .filter(|part| path.as_os_str().is_empty() || !part.as_os_str().is_empty())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
}

/// Return only names, excluding a filesystem root or Windows prefix.
/// The borrowed names can be split or searched from either end.
pub fn names(path: &Path) -> Vec<&OsStr> {
    if path.as_os_str().is_empty() {
        return vec![path.as_os_str()];
    }
    path.components()
        .filter(|part| !matches!(part, Component::Prefix(_) | Component::RootDir))
        .map(|part| part.as_os_str())
        .collect()
}

// WorldEdit's SAFE_FILENAME_REGEX allows ASCII letters, digits and a
// specific punctuation set before the extension. Path confinement and
// regular-file checks are independent and also apply to completion.
pub(crate) fn allowed_characters(name: &str) -> bool {
    name.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"_- ./'$@~!%^*()[]+{},?".contains(&b))
}

/// Existing schematic name policy. Open approved names through the owner's
/// directory handle so a symlink cannot escape the selected root.
pub fn valid_relative_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 1024
        && !name.contains(['\\', ':', '\0'])
        && !name.chars().any(char::is_control)
        && name
            .split('/')
            .all(|s| !s.is_empty() && !s.starts_with('.') && !s.ends_with(['.', ' ']))
        && Path::new(name)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

/// Match WorldEdit's filename rule before resolving a path under a root.
pub(super) fn valid_file_name(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(stem, suffix)| {
        !stem.is_empty()
            && allowed_characters(stem)
            && !suffix.is_empty()
            && suffix.bytes().all(|b| b.is_ascii_alphanumeric())
    })
}

/// File selection is lexical only. Host callbacks own the filesystem and
/// check the selected path under the configured root before returning it.
/// A missing extension preserves a supplied suffix, even if it is unusual.
#[fabric::java_export(class = "dev.rustfabric.worldedit.FileNames", abi = "panama")]
fn candidate(name: &[u16], extension: &[u16], has_extension: bool) -> i32 {
    let mut name = String::from_utf16_lossy(name);
    let mut append = false;
    if has_extension {
        let ext = String::from_utf16_lossy(extension);
        append = !name
            .rsplit_once('.')
            .is_some_and(|(_, given)| !given.is_empty() && given.eq_ignore_ascii_case(&ext));
        if append {
            name.push('.');
            name.push_str(&ext);
        }
    }
    if !valid_file_name(&name) {
        return 0;
    }
    if !valid_relative_name(&name) {
        return -1;
    }
    if append { 2 } else { 1 }
}

/// Keys for sort_by_key. Keep WorldEdit's epoch fallback for unreadable metadata.
pub fn oldest_first(modified: io::Result<SystemTime>) -> SystemTime {
    modified.unwrap_or(SystemTime::UNIX_EPOCH)
}

pub fn newest_first(modified: io::Result<SystemTime>) -> Reverse<SystemTime> {
    Reverse(oldest_first(modified))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn paths_include_the_leaf_and_only_real_parents() {
        for (input, expected) in [
            ("a/b/c", vec!["a", "a/b", "a/b/c"]),
            ("/a/b/c", vec!["/", "/a", "/a/b", "/a/b/c"]),
            ("a", vec!["a"]),
            ("", vec![""]),
            ("/", vec!["/"]),
        ] {
            let actual = iter_paths(Path::new(input)).collect::<Vec<_>>();
            assert_eq!(
                actual,
                expected.into_iter().map(Path::new).collect::<Vec<_>>()
            );
        }
        assert_eq!(names(Path::new("/a/b")), [OsStr::new("a"), OsStr::new("b")]);
    }

    #[test]
    fn name_validation_does_not_normalize_invalid_segments_away() {
        for name in [
            "",
            "..",
            "a/../b",
            "a/./b",
            "/a",
            "C:/b",
            "a\\b",
            "a//b",
            "a/b/",
            "a/hidden.",
            "a/b ",
            "x\0",
            "x\n",
            ".hidden",
            "x/.b",
        ] {
            assert!(!valid_relative_name(name), "{name:?}");
        }
        assert!(valid_relative_name("area/my build.schem"));
        assert!(valid_relative_name(&"a".repeat(1024)));
        assert!(!valid_relative_name(&"a".repeat(1025)));
    }

    #[test]
    fn file_candidates_distinguish_append_invalid_and_unconfined() {
        let units = |s: &str| s.encode_utf16().collect::<Vec<_>>();
        for (path, ext, expected) in [
            ("builds/Player's house [42]+", Some("schem"), 2),
            ("map.SCHEM", Some("schem"), 1),
            ("map.schem", Some("schematic"), 2),
            ("map.", Some("x"), 2),
            ("build.v1", None, 1),
            ("no suffix", None, 0),
            ("", Some("schem"), 0),
            ("file", Some(""), 0),
            ("file", Some("a-b"), 0),
            ("😺", Some("schem"), 0),
            ("../map", Some("schem"), -1),
            ("area/../map", Some("schem"), -1),
            ("/map.js", None, -1),
        ] {
            assert_eq!(
                candidate(&units(path), &units(ext.unwrap_or("")), ext.is_some()),
                expected,
                "{path:?} {ext:?}"
            );
        }
        assert_eq!(candidate(&[0xd800], &units("txt"), true), 0);
    }

    #[test]
    fn inaccessible_metadata_sorts_as_epoch() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(12);
        let missing = || Err(io::Error::from(io::ErrorKind::NotFound));
        assert!(oldest_first(missing()) < oldest_first(Ok(now)));
        assert!(newest_first(missing()) > newest_first(Ok(now)));
    }
}
