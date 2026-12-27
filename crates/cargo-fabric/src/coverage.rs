//! Local static analysis of the same version-pinned inputs used for packaging.
pub(crate) mod events;

use crate::tools::{Tools, digest};
use anyhow::Result;
use fabric_codegen::statics::{self, Catalog};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::Path,
};

pub(crate) fn catalog(tools: &Tools) -> Result<Catalog> {
    // Like generate and coverage reports, standalone CLI requests are local
    // to their working directory. A mod build uses Cargo's resolved target.
    catalog_at(tools, &std::env::current_dir()?.join("target/fabric"))
}

fn catalog_at(tools: &Tools, target: &Path) -> Result<Catalog> {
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
    let dir = target.join("bindings");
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

pub(crate) fn signatures(tools: &Tools) -> Result<String> {
    use fabric_codegen::usage::{Mode, Selection};
    catalog(tools)?.generate(&Selection::new(Mode::Probe, Default::default()))
}

pub(crate) fn prepare_bindings(
    tools: &Tools,
    target: &Path,
    selection: &fabric_codegen::usage::Selection,
    build: &mut std::process::Command,
) -> Result<()> {
    let source = static_source(tools, target, selection)?;
    configure_bindings(
        &target.join("bindings/generated"),
        selection,
        source.as_deref(),
        build,
    )
}

fn configure_bindings(
    dir: &Path,
    selection: &fabric_codegen::usage::Selection,
    source: Option<&str>,
    build: &mut std::process::Command,
) -> Result<()> {
    let generated = fabric_codegen::usage::prepare(dir, selection)?;
    build.env("RUST_FABRIC_BINDINGS", generated);
    // Static methods are keyed by their own contents. Share them with
    // cargo fabric test and selections that differ only in unrelated APIs.
    configure_statics(dir, source, build)
}

fn static_source(
    tools: &Tools,
    target: &Path,
    selection: &fabric_codegen::usage::Selection,
) -> Result<Option<String>> {
    use fabric_codegen::usage::Mode;
    if selection.mode != Mode::Full && !selection.calls.iter().any(|k| k.starts_with("static.")) {
        return Ok(None);
    }
    Ok(Some(catalog_at(tools, target)?.generate(selection)?))
}

fn configure_statics(
    dir: &Path,
    source: Option<&str>,
    build: &mut std::process::Command,
) -> Result<()> {
    build.env_remove("RUST_FABRIC_STATICS");
    let Some(source) = source else {
        return Ok(());
    };
    let path = dir.join(format!("statics-{}.rs", digest(source.as_bytes())));
    fabric_codegen::write_if_changed(&path, source.as_bytes())?;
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
    // Share one mod key through discovery, static selection and test execution.
    let inputs = crate::native::inputs::Inputs::read(project)?;
    let command = |source: Option<&str>| -> Result<Command> {
        let mut test = crate::tools::rust_command("cargo", tools.offline);
        test.args(["test", "--manifest-path"])
            .arg(&project.package.manifest_path)
            .env_remove("RUST_FABRIC_BINDINGS");
        inputs.configure(&mut test);
        project.enable_features(&mut test);
        if tools.offline {
            test.arg("--offline");
        }
        configure_statics(&dir, source, &mut test)?;
        Ok(test)
    };
    let execute = |source: Option<&str>| -> Result<()> {
        let mut test = command(source)?;
        inputs.verify(project)?;
        crate::tools::run(&mut test)?;
        inputs.verify(project)
    };
    loop {
        // Discovery and execution must see the same generated code. Reuse
        // the verified source until discovery adds keys, but check the file
        // again on disk before each launch.
        let source = static_source(tools, &project.target, &selection)?;
        if mode == Mode::Full {
            return execute(source.as_deref());
        }
        let result = command(source.as_deref())?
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
            return execute(source.as_deref());
        }
        let before = selection.calls.len();
        selection.calls.extend(pending);
        anyhow::ensure!(selection.calls.len() > before, "unresolved test statics");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    // TODO: verify restored test inputs on Windows and macOS before adding
    // those targets to this Linux regression for backdated source edits.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "runs Cargo offline with a disposable mod and target directory"]
    fn checked_test_freshness() -> Result<()> {
        use std::{env, time::SystemTime};

        // A child keeps Cargo overrides scoped to the fixture, even under a
        // workspace test runner that supplies an absolute CARGO_TARGET_DIR.
        const CHILD: &str = "RUST_FABRIC_FRESHNESS_CHILD";
        let Some(root) = env::var_os(CHILD).map(std::path::PathBuf::from) else {
            let temp = tempfile::tempdir()?;
            let root = temp.path().canonicalize()?;
            let mut child = Command::new(env::current_exe()?);
            child
                .args([
                    "--ignored",
                    "--exact",
                    "--nocapture",
                    "coverage::tests::checked_test_freshness",
                ])
                .current_dir(&root)
                .env(CHILD, &root)
                .env_remove("CARGO_BUILD_TARGET")
                .env_remove("CARGO_BUILD_TARGET_DIR")
                .env_remove("CARGO_BUILD_BUILD_DIR")
                .env("CARGO_TARGET_DIR", root.join("target"))
                .env("CARGO_PROFILE_TEST_DEBUG", "0")
                .env("CARGO_INCREMENTAL", "0");
            crate::tools::run(&mut child)?;
            assert!(root.join("passed").is_file(), "child test did not run");
            return Ok(());
        };
        assert_eq!(root, env::current_dir()?);
        let dir = tempfile::tempdir_in(&root)?;
        let manifest = dir.path().join("Cargo.toml");
        fs::write(
            &manifest,
            r#"[workspace]
[package]
name = "freshness"
version = "0.1.0"
edition = "2024"
[lib]
crate-type = ["cdylib"]
[features]
default = []
selected = []
"#,
        )?;
        let src = dir.path().join("src");
        fs::create_dir(&src)?;
        let file = src.join("lib.rs");
        fs::write(&file, [])?;
        let tools = Tools::in_directory(dir.path(), true)?;
        let mut project = crate::native::Project::find(None, Some(&manifest))?;
        assert_eq!(project.target, root.join("target/fabric"));
        // Mirror the init macro's Cargo input without a full framework build.
        let fixture = r#"const _: () = { let _ = ::core::option_env!("RUST_FABRIC_MOD_INPUT"); };
#[test]
fn observe() {
    let mode = match (cfg!(feature = "default"), cfg!(feature = "selected")) {
        (true, false) => "default",
        (false, true) => "selected",
        _ => panic!("unexpected features"),
    };
    std::fs::write("observed", format!("MARKER {mode}")).unwrap();
}
"#;
        for (marker, mode) in [
            ("amber", "default"),
            ("ivory", "default"),
            ("ivory", "selected"),
        ] {
            if mode == "selected" {
                project.no_default_features = true;
                project.features.push("selected".to_owned());
            }
            fs::write(&file, fixture.replace("MARKER", marker))?;
            fs::File::open(&file)?.set_modified(SystemTime::UNIX_EPOCH)?;
            run_tests(&tools, &project)?;
            let observed = dir.path().join("observed");
            assert_eq!(fs::read_to_string(&observed)?, format!("{marker} {mode}"));
            fs::remove_file(observed)?;
        }
        drop(fs::File::create_new(root.join("passed"))?);
        Ok(())
    }

    #[test]
    fn selections_share_static_sources_but_keep_distinct_bindings() -> Result<()> {
        use fabric_codegen::usage::{Mode, Selection};
        use std::{path::PathBuf, thread, time::SystemTime};

        let tmp = tempfile::tempdir()?;
        let source = "pub fn translated() {}";
        let expected = tmp
            .path()
            .join(format!("statics-{}.rs", digest(source.as_bytes())));
        let prepare = |tick: bool| -> Result<_> {
            let mut calls = std::collections::BTreeSet::from(["static.mth::square_i32".into()]);
            if tick {
                calls.insert("event.ClientTickEvents.END_CLIENT_TICK".into());
            }
            let selection = Selection::new(Mode::Selected, calls);
            let mut build = Command::new("cargo");
            configure_bindings(tmp.path(), &selection, Some(source), &mut build)?;
            let path = |name: &str| {
                build
                    .get_envs()
                    .find(|(key, _)| *key == name)
                    .and_then(|(_, value)| value.map(PathBuf::from))
                    .unwrap()
            };
            assert_eq!(path("RUST_FABRIC_STATICS"), expected);
            assert_eq!(fs::read_to_string(&expected)?, source);
            let dir = path("RUST_FABRIC_BINDINGS");
            let bytes = fs::read(dir.join("selection.json"))?;
            assert_eq!(serde_json::from_slice::<Selection>(&bytes)?, selection);
            Ok(dir)
        };
        thread::scope(|scope| -> Result<()> {
            let plain = scope.spawn(|| prepare(false));
            let tick = prepare(true)?;
            assert_ne!(plain.join().unwrap()?, tick);
            Ok(())
        })?;

        let file = fs::File::open(&expected)?;
        file.set_modified(SystemTime::UNIX_EPOCH)?;
        let old = file.metadata()?.modified()?;
        prepare(false)?;
        assert_eq!(fs::metadata(expected)?.modified()?, old);
        Ok(())
    }

    #[test]
    fn cached_test_sources_repair_drift_and_clear_stale_overrides() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let source = "pub fn translated() {}";
        let path = tmp
            .path()
            .join(format!("statics-{}.rs", digest(source.as_bytes())));
        let mut test = Command::new("cargo");
        configure_statics(tmp.path(), Some(source), &mut test)?;
        fs::write(&path, "changed during discovery")?;
        configure_statics(tmp.path(), Some(source), &mut test)?;
        assert_eq!(fs::read_to_string(&path)?, source);
        let setting = |test: &Command| {
            test.get_envs()
                .find(|(key, _)| *key == "RUST_FABRIC_STATICS")
                .map(|(_, value)| value.map(std::path::PathBuf::from))
        };
        assert_eq!(setting(&test), Some(Some(path)));
        configure_statics(tmp.path(), None, &mut test)?;
        assert_eq!(setting(&test), Some(None));
        Ok(())
    }
}
