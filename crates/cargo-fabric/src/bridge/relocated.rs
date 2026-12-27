//! Audited, opt-in packaging of compile and runtime classes. Never treat an
//! arbitrary Maven artifact or an untrusted mod JAR as a relocation input.
use super::{hooks, jar};
use crate::{
    hooks::class_name,
    tools::{Tools, digest},
};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::Value;
use std::{
    borrow::Cow,
    collections::BTreeMap,
    fs::File,
    io::{Cursor, Read},
    path::Path,
};
use zip::ZipArchive;

mod linbus;
mod pool;

// The 3.0.4 POM has only checker-qual annotations beyond the JDK. They are
// class-file metadata, not executable dependencies. Do not ship test libraries.
const ID: &str = "kyori-text-api-3.0.4";
const COORDINATE: &str = "net.kyori:text-api:3.0.4";
const SHA256: &str = "a890a80f47d39d1848d04a6a7622c04fd407e6023263c68dc381317bf8135a6d";
const LICENSE: &[u8] = include_bytes!("relocated/kyori-text-api-3.0.4.txt");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    library: String,
    packages: BTreeMap<String, String>,
}

fn selection(settings: &Value) -> Result<Option<Selection>> {
    let Some(entries) = settings.get("java-relocated") else {
        return Ok(None);
    };
    let [entry]: [Selection; 1] = serde_json::from_value(entries.clone())
        .context("expected one java-relocated library with a package map")?;
    ensure!(
        entry.library == ID,
        "unsupported java-relocated library {}",
        entry.library
    );
    ensure!(
        settings.get("java-sources").is_some() || settings.get("java-classes").is_some(),
        "java-relocated requires Java inputs"
    );
    let packages = &entry.packages;
    ensure!(
        packages.len() == 2
            && packages.contains_key("net.kyori.text")
            && packages.contains_key("net.kyori.minecraft"),
        "{ID} requires relocation of both net.kyori.text and net.kyori.minecraft"
    );
    for dest in packages.values() {
        ensure!(
            class_name(dest)
                && ![
                    "java",
                    "javax",
                    "jdk",
                    "sun",
                    "net.kyori",
                    "net.minecraft",
                    "net.fabricmc",
                    "org.spongepowered"
                ]
                .iter()
                .any(|reserved| dest == reserved || dest.starts_with(&format!("{reserved}."))),
            "invalid or reserved relocation package {dest}"
        );
    }
    ensure!(
        packages["net.kyori.text"] != packages["net.kyori.minecraft"],
        "conflicting relocation packages"
    );
    Ok(Some(entry))
}

pub(super) fn enabled(settings: &Value) -> bool {
    settings.get("java-relocated").is_some() || settings.get("java-bundled").is_some()
}

pub(super) fn package(tools: &Tools, settings: &Value, files: &mut jar::Files<'_>) -> Result<()> {
    let selection = selection(settings)?;
    if let Some(libraries) = settings.get("java-bundled") {
        ensure!(
            matches!(libraries.as_array().map(Vec::as_slice), Some([id]) if id == linbus::ID),
            "expected java-bundled = [\"{}\"]",
            linbus::ID
        );
        ensure!(
            settings.get("java-sources").is_some() || settings.get("java-classes").is_some(),
            "java-bundled requires Java inputs"
        );
        linbus::package(tools, files)?;
    }
    let Some(entry) = selection else {
        return Ok(());
    };
    let bytes = tools.relocation_input(COORDINATE, "MIT", SHA256)?;
    // Check the exact in-memory snapshot before interpreting any class bytes.
    ensure!(digest(&bytes) == SHA256, "changed relocation input {ID}");
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    let prefixes = entry
        .packages
        .iter()
        .map(|(src, dst)| (format!("{}/", src.replace('.', "/")), dst.replace('.', "/")))
        .collect::<Vec<_>>();
    let mut names = BTreeMap::new();
    for file in archive.file_names() {
        let file = file?;
        if file.ends_with('/') || file == "META-INF/MANIFEST.MF" {
            continue;
        }
        let name = file
            .strip_suffix(".class")
            .context("unexpected relocation resource")?;
        let mapped = prefixes
            .iter()
            .find_map(|(prefix, dest)| {
                name.strip_prefix(prefix)
                    .map(|suffix| format!("{dest}/{suffix}"))
            })
            .with_context(|| format!("unmapped class {name}"))?;
        names.insert(name.to_owned(), mapped);
    }
    ensure!(names.len() == 83, "unexpected {ID} class inventory");
    let mut input = Vec::new();
    for (old, new) in &names {
        input.clear();
        archive
            .by_name(&format!("{old}.class"))?
            .read_to_end(&mut input)?;
        hooks::insert_class(
            format!("{new}.class"),
            pool::relocate(&input, &names)?,
            files,
        )?;
    }
    let notice = format!("META-INF/licenses/{ID}.txt");
    ensure!(!files.contains_key(&notice), "duplicate notice {notice}");
    files.insert(notice, Cow::Borrowed(LICENSE));
    Ok(())
}

/// Recreate the expected bytecode and notice independently of the mod's
/// own reports. Read at most one byte beyond each known member length.
pub(super) fn verify(tools: &Tools, settings: &Value, path: &Path) -> Result<()> {
    let mut files = jar::Files::new();
    package(tools, settings, &mut files)?;
    if files.is_empty() {
        return Ok(());
    }
    let mut archive = ZipArchive::new(File::open(path)?)?;
    ensure!(!archive.has_duplicate_names(), "duplicate mod JAR entries");
    let mut actual = Vec::new();
    for (name, expected) in files {
        let member = archive
            .by_name(&name)
            .with_context(|| format!("missing bundled entry {name}"))?;
        actual.clear();
        member
            .take(expected.len() as u64 + 1)
            .read_to_end(&mut actual)?;
        ensure!(
            actual.as_slice() == expected.as_ref(),
            "altered bundled entry {name}"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests;
