// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Test-only permission resolution for the upstream Bukkit unit tests.
//! This adapter is excluded from both Fabric mods.

use fabric::java::{JObject, Java};
use fabric::{Result, prelude::*};

#[fabric::init(id = "worldedit_permission_tests")]
pub struct Permissions;

impl ModInitializer for Permissions {
    fn on_initialize() {}
}

#[fabric::java_method(
    class = "java.util.function.ToIntFunction",
    kind = "virtual",
    name = "applyAsInt"
)]
fn lookup(java: &mut Java, source: &JObject, key: &JObject) -> Result<i32> {}

/// Resolve the most specific match. An explicit denial overrides any parent wildcard.
fn allowed<E>(
    permission: &str,
    mut probe: impl FnMut(&str) -> std::result::Result<i32, E>,
) -> std::result::Result<bool, E> {
    let mut name = permission;
    let direct = probe(name)?;
    if direct != 0 {
        return Ok(direct > 0);
    }
    while let Some((prefix, _)) = name.rsplit_once('.') {
        let decision = probe(&format!("{prefix}.*"))?;
        if decision != 0 {
            return Ok(decision > 0);
        }
        name = prefix;
    }
    Ok(probe("*")? > 0)
}

#[fabric::java_export(class = "dev.rustfabric.permissions.Rules", name = "check")]
fn check(java: &mut Java, source: JObject, key: String, group: bool) -> Result<bool> {
    let mut probe = |name: &str| {
        let value = java.env.new_string(name)?;
        lookup(java, &source, value.as_ref())
    };
    if group {
        return Ok(probe(&format!("group.{key}"))? > 0);
    }
    allowed(&key, probe)
}

#[cfg(test)]
mod tests {
    use super::allowed;

    #[test]
    fn explicit_deny_wins_and_absent_wildcards_fall_back() {
        let perms = |key: &str| -> Result<i32, ()> {
            Ok(match key {
                "edit.save.private" | "edit.admin.*" => -1,
                "edit.*" => 1,
                _ => 0,
            })
        };
        assert_eq!(allowed("edit.save.private", perms), Ok(false));
        assert_eq!(allowed("edit.save.public", perms), Ok(true));
        assert_eq!(allowed("edit.admin.start", perms), Ok(false));
        assert_eq!(allowed("misc", perms), Ok(false));
    }
}
