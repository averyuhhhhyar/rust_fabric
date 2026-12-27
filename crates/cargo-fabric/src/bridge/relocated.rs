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

mod pool;

// Adventure's runtime closure is API + Key. JetBrains and JSpecify
// annotations are metadata, not runtime class providers.
const ID: &str = "adventure-api-5.2.0";
const PACKAGE: &str = "net.kyori.adventure";
const LICENSE: &[u8] = include_bytes!("relocated/adventure-api-5.2.0.txt");
const INPUTS: [(&str, &str, usize); 2] = [
    (
        "net.kyori:adventure-api:5.2.0",
        "7e52fe7190be3e87b3b3f71712cfa12315fcd27109f302a7b440c12f01fae827",
        342,
    ),
    (
        "net.kyori:adventure-key:5.2.0",
        "0184d173200e2eef8fbc791f622d1d58fd459f8930c616b5a4fe79e83eda6c55",
        11,
    ),
];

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
        packages.len() == 1 && packages.contains_key(PACKAGE),
        "{ID} requires relocation of {PACKAGE}"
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
    Ok(Some(entry))
}

pub(super) fn enabled(settings: &Value) -> bool {
    settings.get("java-relocated").is_some() || settings.get("java-bundled").is_some()
}

pub(super) fn package(tools: &Tools, settings: &Value, files: &mut jar::Files<'_>) -> Result<()> {
    ensure!(
        settings.get("java-bundled").is_none(),
        "unsupported java-bundled metadata"
    );
    let Some(entry) = selection(settings)? else {
        return Ok(());
    };
    let mut names = BTreeMap::new();
    let mut inputs = BTreeMap::new();
    for (coordinate, sha, count) in INPUTS {
        let bytes = tools.relocation_input(coordinate, "MIT", sha)?;
        ensure!(
            digest(&bytes) == sha,
            "changed relocation input {coordinate}"
        );
        library(
            bytes,
            &entry.packages[PACKAGE],
            count,
            &mut names,
            &mut inputs,
        )?;
    }
    let notice = format!("META-INF/licenses/{ID}.txt");
    ensure!(!files.contains_key(&notice), "duplicate notice {notice}");
    files.insert(notice, Cow::Borrowed(LICENSE));
    for (old, input) in inputs {
        hooks::insert_class(
            format!("{}.class", names[&old]),
            pool::relocate(&input, &names)?,
            files,
        )?;
    }
    Ok(())
}

fn library(
    bytes: Vec<u8>,
    destination: &str,
    count: usize,
    names: &mut BTreeMap<String, String>,
    inputs: &mut BTreeMap<String, Vec<u8>>,
) -> Result<()> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    ensure!(!archive.has_duplicate_names(), "duplicate {ID} input");
    let prefix = format!("{}/", PACKAGE.replace('.', "/"));
    let dest = destination.replace('.', "/");
    let start = names.len();
    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let path = file.name()?;
        // The combined mod loads on the classpath, not as two JPMS modules.
        if path.ends_with('/')
            || matches!(path.as_ref(), "META-INF/MANIFEST.MF" | "module-info.class")
        {
            continue;
        }
        let name = path
            .strip_suffix(".class")
            .context("unexpected relocation resource")?;
        let suffix = name
            .strip_prefix(&prefix)
            .with_context(|| format!("unmapped class {name}"))?;
        let mapped = format!("{dest}/{suffix}");
        ensure!(
            names.insert(name.to_owned(), mapped).is_none(),
            "duplicate relocation input {name}"
        );
        let name = name.to_owned();
        file.read_to_end(inputs.entry(name).or_default())?;
    }
    ensure!(
        names.len() - start == count,
        "unexpected {ID} class inventory"
    );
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
