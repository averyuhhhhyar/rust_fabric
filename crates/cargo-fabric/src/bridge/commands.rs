//! Generate and verify the selected Brigadier adapter and block batch methods.
use super::{Mod, Plan, hooks};
use anyhow::{Result, ensure};
use cafebabe::ParseOptions;
use std::{path::Path, process::Command};

pub(super) fn compile(m: &Mod, plan: &Plan, tmp: &Path, javac: &mut Command) -> Result<()> {
    if plan.includes("server.commands") {
        let blocks = if plan.includes("server.blocks") {
            include_str!("../../../../java/bridge/ServerBlocks.java.in")
        } else {
            ""
        };
        let entities = if plan.includes("server.block_entities") {
            include_str!("../../../../java/bridge/ServerBlockEntities.java.in")
        } else {
            ""
        };
        hooks::source(
            tmp,
            &format!("{}.ServerCommands", m.namespace),
            &include_str!("../../../../java/bridge/ServerCommands.java.in")
                .replace("@BLOCKS@", blocks)
                .replace("@BLOCK_ENTITIES@", entities),
            javac,
        )?;
    }
    Ok(())
}

pub(super) fn check(class: Option<&[u8]>, prefix: &str, plan: &Plan) -> Result<()> {
    use cafebabe::MethodAccessFlags as Method;
    ensure!(
        class.is_some() == plan.includes("server.commands"),
        "unexpected or missing ServerCommands class"
    );
    let Some(bytes) = class else {
        return Ok(());
    };
    let adapter =
        cafebabe::parse_class_with_options(bytes, ParseOptions::default().parse_bytecode(false))?;
    ensure!(
        *adapter.this_class == format!("{prefix}/ServerCommands"),
        "wrong server command class"
    );
    let blocks = plan.includes("server.blocks");
    let entities = plan.includes("server.block_entities");
    for (name, descriptor, enabled) in [
        ("install", "()V", true),
        ("replyStyled", "(Ljava/lang/String;[I)V", true),
        ("teleportPlayer", "(DDD)Z", true),
        ("snapshot", "(IIIIII)[I", blocks),
        ("stateTraits", "(I)I", blocks),
        ("apply", "([I)[I", blocks),
        ("blockState", "(Ljava/lang/String;)I", blocks),
        ("blockName", "(I)Ljava/lang/String;", blocks),
        ("snapshotWithEntities", "(IIIIII)[I", entities),
        ("applyWithEntities", "([I[BI)[I", entities),
        ("takeEntities", "()[B", entities),
    ] {
        let mut matching = adapter.methods.iter().filter(|m| *m.name == *name);
        let method = matching.next();
        ensure!(
            method.is_some() == enabled && matching.next().is_none(),
            "unexpected or missing server method {name}"
        );
        if let Some(method) = method {
            ensure!(
                method.descriptor.to_string() == descriptor
                    && method.access_flags.contains(Method::STATIC) == (name == "install")
                    && !method.access_flags.contains(Method::NATIVE),
                "wrong server command signature for {name}"
            );
        }
    }
    Ok(())
}
