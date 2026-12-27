// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! WorldEditCommands.version. Describe this implementation separately
//! from the upstream compatibility target.
use super::{
    Arguments, Call,
    feedback::{GRAY, PURPLE, rich, span},
    pagination,
};
use crate::Result;
use fabric::server::chat::RichSpan;

const PORT: &str = env!("CARGO_PKG_VERSION");
const TARGET: &str = "7.4.7-beta-01+113916974";
const PLATFORM: &str = "Fabric-Rust";
const CAPABILITIES: [(&str, &str); 6] = [
    ("GAME_HOOKS", PLATFORM),
    ("CONFIGURATION", PLATFORM),
    ("USER_COMMANDS", PLATFORM),
    ("PERMISSIONS", PLATFORM),
    ("WORLDEDIT_CUI", PLATFORM),
    ("WORLD_EDITING", PLATFORM),
];

fn header(title: &'static str) -> Vec<RichSpan<'static>> {
    let border = rich(
        pagination::border(title.encode_utf16().count()).unwrap_or(""),
        GRAY,
    )
    .strikethrough();
    vec![
        border,
        RichSpan::new(" "),
        RichSpan::new(title),
        RichSpan::new(" "),
        border,
        RichSpan::new("\n"),
    ]
}

fn description() -> String {
    format!("({PORT}, upstream target {TARGET})")
}

pub(super) fn version(call: &mut Call, args: &mut Arguments) -> Result<()> {
    args.finish()?;
    call.source
        .reply_styled(&[span("WorldEdit version ", PURPLE), span(PORT, PURPLE)])?;
    call.info("https://github.com/EngineHub/WorldEdit/")?;
    let versions = description();
    let mut platform = header("Platforms");
    platform.extend([
        rich("* ", GRAY),
        rich(PLATFORM, GRAY).hover("rustfabric:worldedit", None),
        rich(&versions, GRAY),
        RichSpan::new("\n"),
    ]);
    call.source.reply_rich(&platform)?;
    let mut capabilities = header("Capabilities");
    for (name, provider) in CAPABILITIES {
        let provider = if name == "WORLDEDIT_CUI" && !super::cui::available() {
            "none"
        } else {
            provider
        };
        capabilities.extend([
            rich(name, GRAY),
            rich(": ", GRAY),
            rich(provider, GRAY),
            RichSpan::new("\n"),
        ]);
    }
    call.source.reply_rich(&capabilities)?;
    Ok(())
}

/// Re-read the port's supported worldedit.properties settings. Sessions,
/// current tool bindings, clipboards and history remain owned by their actors.
pub(super) fn reload(call: &mut Call, args: &mut Arguments) -> Result<()> {
    args.finish()?;
    crate::settings::clear();
    crate::settings::load(call.source)?;
    call.info("Configuration reloaded!")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinguish_port_identity_from_the_pinned_compatibility_target() {
        assert_eq!(PLATFORM, "Fabric-Rust");
        assert_ne!(PORT, TARGET);
        assert_eq!(
            description(),
            format!("({PORT}, upstream target 7.4.7-beta-01+113916974)")
        );
        assert!(!CAPABILITIES.iter().any(|(_, p)| *p == "Fabric-Official"));
    }
}
