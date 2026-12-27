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

mod gson;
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
    gson: Option<gson::Mode>,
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
    if entry.gson.is_some() {
        ensure!(
            settings.get("java-sources").is_some()
                && settings["java-provided"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|x| x == "gson")),
            "custom-style requires java-sources and Minecraft-provided gson"
        );
    }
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
    let mut names = BTreeMap::new();
    let mut inputs = BTreeMap::new();
    library(
        tools,
        &entry,
        (ID, COORDINATE, SHA256, 83, LICENSE),
        &mut names,
        &mut inputs,
        files,
    )?;
    if entry.gson.is_some() {
        library(tools, &entry, gson::LIBRARY, &mut names, &mut inputs, files)?;
        // Keep the name for descriptors in GsonComponentSerializer, never the upstream implementation.
        ensure!(
            inputs.remove(gson::STYLE).is_some(),
            "missing upstream StyleSerializer"
        );
        let style = &names[gson::STYLE];
        ensure!(
            !files.contains_key(&format!("{style}.class")),
            "StyleSerializer must come from java-sources"
        );
    }
    for (old, input) in inputs {
        hooks::insert_class(
            format!("{}.class", names[&old]),
            pool::relocate(&input, &names)?,
            files,
        )?;
    }
    Ok(())
}

type Library = (
    &'static str,
    &'static str,
    &'static str,
    usize,
    &'static [u8],
);

fn library(
    tools: &Tools,
    entry: &Selection,
    (id, coordinate, sha, count, license): Library,
    names: &mut BTreeMap<String, String>,
    inputs: &mut BTreeMap<String, Vec<u8>>,
    files: &mut jar::Files<'_>,
) -> Result<()> {
    let bytes = tools.relocation_input(coordinate, "MIT", sha)?;
    ensure!(digest(&bytes) == sha, "changed relocation input {id}");
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    ensure!(!archive.has_duplicate_names(), "duplicate {id} input");
    let prefixes = entry
        .packages
        .iter()
        .map(|(src, dst)| (format!("{}/", src.replace('.', "/")), dst.replace('.', "/")))
        .collect::<Vec<_>>();
    let start = names.len();
    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let path = file.name()?;
        if path.ends_with('/') || path == "META-INF/MANIFEST.MF" {
            continue;
        }
        let name = path
            .strip_suffix(".class")
            .context("unexpected relocation resource")?;
        let mapped = prefixes
            .iter()
            .find_map(|(prefix, dest)| {
                name.strip_prefix(prefix)
                    .map(|suffix| format!("{dest}/{suffix}"))
            })
            .with_context(|| format!("unmapped class {name}"))?;
        ensure!(
            names.insert(name.to_owned(), mapped).is_none(),
            "duplicate relocation input {name}"
        );
        let name = name.to_owned();
        file.read_to_end(inputs.entry(name).or_default())?;
    }
    ensure!(
        names.len() - start == count,
        "unexpected {id} class inventory"
    );
    let notice = format!("META-INF/licenses/{id}.txt");
    ensure!(!files.contains_key(&notice), "duplicate notice {notice}");
    files.insert(notice, Cow::Borrowed(license));
    Ok(())
}

fn replacement(settings: &Value) -> Result<Option<String>> {
    Ok(selection(settings)?.filter(|s| s.gson.is_some()).map(|s| {
        format!(
            "{}/serializer/gson/StyleSerializer",
            s.packages["net.kyori.text"].replace('.', "/")
        )
    }))
}

pub(super) fn check_replacement(settings: &Value, compiled: &jar::Files<'_>) -> Result<()> {
    if let Some(name) = replacement(settings)? {
        let bytes = compiled
            .get(&format!("{name}.class"))
            .context("missing custom StyleSerializer")?;
        gson::check(&name, bytes)?;
    }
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
    if let Some(name) = replacement(settings)? {
        let class = archive
            .by_name(&format!("{name}.class"))
            .context("missing custom StyleSerializer")?;
        let size = class.size();
        ensure!(size <= 1024 * 1024, "oversized custom StyleSerializer");
        class.take(size + 1).read_to_end(&mut actual)?;
        ensure!(
            actual.len() as u64 == size,
            "unexpected custom StyleSerializer size"
        );
        gson::check(&name, &actual)?;
    }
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
