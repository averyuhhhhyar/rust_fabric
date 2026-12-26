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
    fn inaccessible_metadata_sorts_as_epoch() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(12);
        let missing = || Err(io::Error::from(io::ErrorKind::NotFound));
        assert!(oldest_first(missing()) < oldest_first(Ok(now)));
        assert!(newest_first(missing()) > newest_first(Ok(now)));
    }
}
