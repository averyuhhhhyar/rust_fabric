// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! WorldEditCommands.version. Describe this implementation separately
//! from the upstream compatibility target.
use super::{
    Arguments, Call,
    feedback::{ACCENT, GRAY, LINK, PRIMARY, rich},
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
        rich(title, PRIMARY).bold(),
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
    call.source.reply_rich(&[
        rich("RustEdit", PRIMARY).bold(),
        rich(" version ", PRIMARY),
        rich(PORT, ACCENT),
    ])?;
    call.source.reply_rich(&[
        rich("Upstream ", GRAY),
        rich("https://github.com/EngineHub/WorldEdit/", LINK),
    ])?;
    let versions = description();
    let mut platform = header("Platforms");
    platform.extend([
        rich("* ", GRAY),
        rich(PLATFORM, ACCENT).hover("rustedit", None),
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
            rich(name, ACCENT),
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
    call.source.with_java(crate::compat::lifecycle::reload)?;
    call.info("Configuration reloaded!")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capability_headings_use_the_same_red_as_feedback() {
        let line = header("Capabilities");
        assert_eq!(
            line[2],
            RichSpan::new("Capabilities").color(0xff5555).bold()
        );
        assert_eq!(line.first(), line.get(4));
    }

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
