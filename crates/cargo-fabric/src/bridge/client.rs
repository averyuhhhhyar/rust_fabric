//! Only compile the client helpers selected by the linked native module.
use super::{Mod, Plan, hooks};
use anyhow::{Result, ensure};
use cafebabe::{MethodAccessFlags as Method, ParseOptions};
use std::{fs::File, io::Read, path::Path, process::Command};
use zip::ZipArchive;

pub(super) fn compile(m: &Mod, plan: &Plan, tmp: &Path, javac: &mut Command) -> Result<()> {
    if plan.includes("client.nearby_blocks") {
        hooks::source(
            tmp,
            &format!("{}.ClientSections", m.namespace),
            include_str!("../../../../java/bridge/client/ClientSections.java.in"),
            javac,
        )?;
    }
    Ok(())
}

pub(super) fn inspect(archive: &mut ZipArchive<File>, prefix: &str, plan: &Plan) -> Result<()> {
    let class = format!("{prefix}/ClientSections");
    let path = format!("{class}.class");
    let required = plan.includes("client.nearby_blocks");
    ensure!(
        archive.index_for_name(&path).is_some() == required,
        "unexpected or missing {path}"
    );
    if required {
        let mut bytes = Vec::new();
        archive.by_name(&path)?.read_to_end(&mut bytes)?;
        let adapter = cafebabe::parse_class_with_options(
            &bytes,
            ParseOptions::default().parse_bytecode(false),
        )?;
        ensure!(
            *adapter.this_class == class
                && adapter.methods.iter().any(|m| {
                    *m.name == *"readBox"
                        && m.descriptor.to_string() == "(Lnet/minecraft/client/Minecraft;I)[I"
                        && m.access_flags.contains(Method::STATIC)
                        && !m.access_flags.intersects(Method::NATIVE | Method::PRIVATE)
                }),
            "incorrect ClientSections.readBox signature"
        );
    }
    Ok(())
}
