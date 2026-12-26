//! Local static analysis of the same version-pinned inputs used for packaging.
use crate::tools::{Tools, digest};
use anyhow::Result;
use fabric_codegen::statics::{self, Catalog};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
};

pub(crate) fn catalog(tools: &Tools) -> Result<Catalog> {
    let [game, api, loader] = tools.static_inputs()?;
    // Cache only the analysis of immutable, digest-verified inputs. A compiler
    // change invalidates the cache even when the game version stays the same.
    let key = digest(
        concat!(
            include_str!("../../../versions/26.4.1-tools.json"),
            include_str!("../../fabric-codegen/src/statics/mod.rs"),
            include_str!("../../fabric-codegen/src/statics/lower.rs"),
            include_str!("../../fabric-codegen/src/statics/emit.rs")
        )
        .as_bytes(),
    );
    let dir = std::env::current_dir()?.join("target/fabric/bindings");
    let cache = dir.join(format!("statics-{key}.json"));
    if let Ok(bytes) = fs::read(&cache)
        && let Ok(report) = serde_json::from_slice(&bytes)
    {
        return Ok(report);
    }
    let report = statics::scan(&game, &api, &loader)?;
    fs::create_dir_all(&dir)?;
    let mut staged = tempfile::NamedTempFile::new_in(&dir)?;
    serde_json::to_writer(&mut staged, &report)?;
    staged.persist(cache)?;
    Ok(report)
}

pub fn report(tools: &Tools, query: Option<&str>, json: bool) -> Result<()> {
    let mut catalog = catalog(tools)?;
    let merged = crate::loom::merged_jar(tools)?;
    catalog.include_merged(&merged)?;
    let mut counts = BTreeMap::new();
    let mut out = io::BufWriter::new(io::stdout().lock());
    let needle = query.unwrap_or("").to_ascii_lowercase();
    let methods = catalog
        .methods
        .iter()
        .filter(|m| {
            let name = m.id();
            needle.is_empty()
                || name.to_ascii_lowercase().contains(&needle)
                || m.rust.as_ref().is_some_and(|s| s.contains(&needle))
                || m.module.contains(&needle)
        })
        .collect::<Vec<_>>();
    for m in &methods {
        let source = match m.module.as_str() {
            "minecraft" => "minecraft",
            "fabric-loader" => "fabric-loader",
            _ => "fabric-api",
        };
        let count = counts.entry(source).or_insert([0_usize; 3]);
        count[0] += 1;
        count[1] += usize::from(m.eligible);
        count[2] += usize::from(m.rust.is_some());
    }
    if json {
        if query.is_some() {
            serde_json::to_writer_pretty(&mut out, &methods)?;
        } else {
            let summary = counts
                .iter()
                .map(|(source, [total, eligible, native])| {
                    (
                        source,
                        serde_json::json!({"total":total,"eligible":eligible,"native":native}),
                    )
                })
                .collect::<BTreeMap<_, _>>();
            serde_json::to_writer_pretty(
                &mut out,
                &serde_json::json!({"summary":summary,"methods":methods}),
            )?;
        }
        writeln!(out)?;
    } else if query.is_some() {
        for m in methods {
            if let Some(path) = &m.rust {
                writeln!(out, "{}  fabric::statics::{path}", m.id())?;
            } else {
                writeln!(
                    out,
                    "{}  JVM ({})",
                    m.id(),
                    m.reason.as_deref().unwrap_or("unknown")
                )?;
            }
        }
    } else {
        writeln!(
            out,
            "Source             Public static    Eligible    Native    JVM"
        )?;
        for (source, [total, eligible, native]) in counts {
            writeln!(
                out,
                "{source:18} {total:13} {eligible:11} {native:9} {:6}",
                total - native
            )?;
        }
        writeln!(
            out,
            "Use --json for individual descriptors, reasons and dependencies."
        )?;
    }
    out.flush()?;
    Ok(())
}

pub(crate) fn signatures(tools: &Tools, path: &std::path::Path, check: bool) -> Result<()> {
    use fabric_codegen::usage::{Mode, Selection};
    let source = catalog(tools)?.generate(&Selection::new(Mode::Probe, Default::default()))?;
    if fs::read_to_string(path).is_ok_and(|v| v == source) {
        return Ok(());
    }
    anyhow::ensure!(
        !check,
        "static signatures are outdated, run cargo fabric generate"
    );
    fs::write(path, source)?;
    Ok(())
}

pub(crate) fn prepare(
    tools: &Tools,
    dir: &std::path::Path,
    selection: &fabric_codegen::usage::Selection,
    build: &mut std::process::Command,
) -> Result<()> {
    use fabric_codegen::usage::Mode;
    build.env_remove("RUST_FABRIC_STATICS");
    if selection.mode != Mode::Full && !selection.calls.iter().any(|k| k.starts_with("static.")) {
        return Ok(());
    }
    let source = catalog(tools)?.generate(selection)?;
    let path = dir.join(format!("statics-{}.rs", digest(source.as_bytes())));
    if !fs::read_to_string(&path).is_ok_and(|v| v == source) {
        let mut temp = tempfile::NamedTempFile::new_in(dir)?;
        temp.write_all(source.as_bytes())?;
        temp.persist(&path)?;
    }
    build.env("RUST_FABRIC_STATICS", path);
    Ok(())
}

/// Test-only code can use a different set of statics from the cdylib. Link
/// test executables first and inspect their reachable calls before running
/// any test. Mods with no static calls keep working from a loader-only cache.
pub(crate) fn run_tests(tools: &Tools, project: &crate::native::Project) -> Result<()> {
    use cargo_metadata::Message;
    use fabric_codegen::usage::{Mode, Selection};
    use std::process::Command;

    let dir = project.target.join("bindings/generated");
    fs::create_dir_all(&dir)?;
    let mode = if project.full_api {
        Mode::Full
    } else {
        Mode::Selected
    };
    let mut selection = Selection::new(mode, Default::default());
    let command = |selection: &Selection| -> Result<Command> {
        let mut test = Command::new("cargo");
        test.args(["test", "--manifest-path"])
            .arg(&project.package.manifest_path)
            .env_remove("RUST_FABRIC_BINDINGS");
        project.enable_features(&mut test);
        if tools.offline {
            test.arg("--offline");
        }
        prepare(tools, &dir, selection, &mut test)?;
        Ok(test)
    };
    if mode == Mode::Full {
        return crate::tools::run(&mut command(&selection)?);
    }
    loop {
        let result = command(&selection)?
            .args(["--no-run", "--message-format=json-render-diagnostics"])
            .output()?;
        io::stderr().write_all(&result.stderr)?;
        anyhow::ensure!(result.status.success(), "Rust test build failed");
        let mut pending = std::collections::BTreeSet::new();
        for message in Message::parse_stream(result.stdout.as_slice()) {
            if let Message::CompilerArtifact(artifact) = message?
                && artifact.package_id == project.package.id
                && artifact.profile.test
                && let Some(executable) = artifact.executable
            {
                pending.extend(
                    crate::native::binding_keys(&fs::read(executable)?)?
                        .into_iter()
                        .filter(|key| key.starts_with("static.")),
                );
            }
        }
        if pending.is_empty() {
            break;
        }
        let before = selection.calls.len();
        selection.calls.extend(pending);
        anyhow::ensure!(selection.calls.len() > before, "unresolved test statics");
    }
    crate::tools::run(&mut command(&selection)?)
}
