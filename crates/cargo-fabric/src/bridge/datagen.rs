//! Fabric's data generator consumes the same Rust-generated JSON as the JAR.
//! The provider is compiled once per Java shape. Edits to data change only
//! the selected resources and their sorted digest index.
use super::{Mod, Plan, jar::Files};
use anyhow::{Context, Result, ensure};
use std::{borrow::Cow, fs, io::Read, path::Path, process::Command};
use zip::ZipArchive;

pub(crate) const INDEX: &str = "META-INF/rustfabric/datagen.sha256";
const TEMPLATE: &str = include_str!("../../../../java/bridge/content/ServerPack.java.in");

pub(super) fn compile(m: &Mod, plan: &Plan, tmp: &Path, javac: &mut Command) -> Result<()> {
    if plan.includes("content.builtin_packs") {
        let file = tmp.join("ContentPacks.java");
        let source = include_str!("../../../../java/bridge/content/ContentPacks.java.in")
            .replace("@PACKAGE@", &m.namespace)
            .replace("@ID@", &m.id)
            .replace("@INDEX@", crate::native::assets::PACK_INDEX);
        fs::write(&file, source)?;
        javac.arg(file);
    }

    if plan.includes("content.datagen") {
        let file = tmp.join("ServerPack.java");
        let source = TEMPLATE
            .replace("@PACKAGE@", &m.namespace)
            .replace("@INDEX@", INDEX)
            .replace("@MAX@", &crate::native::assets::MAX_FILE.to_string());
        fs::write(&file, source)?;
        javac.arg(file);
    }
    Ok(())
}

pub(super) fn package(m: &Mod, plan: &Plan, files: &mut Files<'_>) -> Result<()> {
    if plan.includes("content.datagen") {
        ensure!(
            !files.contains_key(INDEX),
            "reserved generator index {INDEX}"
        );
        files.insert(INDEX.into(), Cow::Owned(m.assets.data_index()?));
    }
    Ok(())
}

pub(super) fn inspect(
    m: &Mod,
    plan: &Plan,
    archive: &mut ZipArchive<fs::File>,
    prefix: &str,
) -> Result<()> {
    let packs = plan.includes("content.builtin_packs");
    ensure!(
        archive
            .index_for_name(&format!("{prefix}/ContentPacks.class"))
            .is_some()
            == packs
            && archive
                .index_for_name(crate::native::assets::PACK_INDEX)
                .is_some()
                == packs,
        "built-in pack adapter and index must match their selection"
    );
    if !plan.includes("content.datagen") {
        ensure!(
            archive.index_for_name(INDEX).is_none(),
            "unexpected generator index"
        );
        return Ok(());
    }
    ensure!(
        archive
            .index_for_name(&format!("{prefix}/ServerPack$Provider.class"))
            .is_some(),
        "missing Rust Fabric data provider"
    );
    let expected = m.assets.data_index()?;
    let mut actual = Vec::new();
    archive
        .by_name(INDEX)
        .context("missing generator index")?
        .take(expected.len() as u64 + 1)
        .read_to_end(&mut actual)?;
    ensure!(actual == expected, "incorrect Rust Fabric data index");
    Ok(())
}
