// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! GeneralCommands.world, WorldConverter and the Fabric CoreMcWorld identity.
use super::{Arguments, Call};
use crate::{Error, Result, local_session};
use fabric::server::commands::{Context, LevelInfo};

fn id(level: &LevelInfo) -> String {
    format!("{}_{}", level.name, level.dimension_type)
}

pub(super) fn suggestions(source: &mut Context, prefix: &str) -> fabric::Result<Vec<String>> {
    Ok(source
        .levels()?
        .iter()
        .map(id)
        .filter(|name| name.starts_with(prefix))
        .collect())
}

pub(super) fn select(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let input = args.next();
    args.finish()?;
    let identity = call.source.player_id()?.unwrap_or_default();
    let Some(raw) = input else {
        call.source.forget_items(&super::tool::TOOLS)?;
        local_session::set_world(identity, None);
        return call.info("Removed world override.");
    };
    let choice = call
        .source
        .levels()?
        .into_iter()
        .find(|level| id(level) == raw)
        .ok_or_else(|| {
            Error::bad_value("[world]", format!("Not a valid world: {raw}"), "any world")
        })?;
    // The command compares save name + dimension type, while server
    // operations need the actual dimension key. Store only the latter.
    call.source.forget_items(&super::tool::TOOLS)?;
    local_session::set_world(identity, Some(choice.dimension));
    call.info(format!(
        "Set the world override to {raw}. (Use //world to go back to default)"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_id_uses_dimension_type_even_for_custom_level_keys() {
        let level = LevelInfo {
            name: "Test 🔨".to_string(),
            dimension_type: "minecraft:overworld".to_string(),
            dimension: "example:island".to_string(),
        };
        assert_eq!(id(&level), "Test 🔨_minecraft:overworld");
    }
}
