//! Managed Gradle is used only for generating bindings and launching games.
use crate::{
    native::Project,
    tools::{Tools, run},
};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
    fs::{self, File},
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

fn put(path: &Path, contents: &[u8]) -> Result<()> {
    if fs::read(path).is_ok_and(|old| old == contents) {
        return Ok(());
    }
    fs::create_dir_all(path.parent().context("missing parent directory")?)?;
    fs::write(path, contents)?;
    Ok(())
}

fn gradle(tools: &Tools, root: &Path) -> Result<Command> {
    let java = root.join("java");
    macro_rules! asset {
        ($path:literal) => {
            put(
                &root.join($path),
                include_bytes!(concat!("../../../", $path)),
            )?
        };
    }
    asset!("versions/26.4.1.properties");
    asset!("java/settings.gradle");
    asset!("java/build.gradle");
    asset!("java/gradle.properties");
    let mut cmd = tools.gradle()?;
    cmd.current_dir(java);
    Ok(cmd)
}

pub fn generate(tools: &Tools, check: bool, output: Option<PathBuf>) -> Result<()> {
    let root = std::env::current_dir()?;
    let cache = root.join("target/fabric/bindings");
    let inputs = cache.join("inputs.json");
    let framework = root.join("crates/fabric-bindings");
    let out = output.unwrap_or_else(|| {
        if framework.join("Cargo.toml").exists() {
            framework.join("src/generated.rs")
        } else {
            cache.join("generated.rs")
        }
    });
    run(gradle(tools, &cache)?
        .arg("bindingInputs")
        .arg(format!(
            "-PbindingModules={}",
            fabric_codegen::modules().join(",")
        ))
        .arg(format!("-PbindingInputsFile={}", inputs.display())))?;
    fabric_codegen::generate(&inputs, &out, check)?;
    crate::coverage::signatures(tools, &out.with_file_name("statics.rs"), check)
}

fn default_tests(root: &Path) -> Result<PathBuf> {
    let dir = root.join("harness");
    macro_rules! asset {
        ($path:literal) => {
            put(
                &dir.join($path),
                include_bytes!(concat!("../../../tests/gametests/", $path)),
            )?
        };
    }
    asset!("java/dev/rustfabric/tests/ClientSmoke.java");
    asset!("java/dev/rustfabric/tests/ServerSmoke.java");
    asset!("resources/fabric.mod.json");
    Ok(dir)
}

#[derive(Deserialize)]
struct Assertions {
    prefixes: Vec<String>,
    lines: Vec<String>,
}

impl Assertions {
    fn check(&self, output: &str) -> Result<()> {
        let actual: Vec<_> = output
            .lines()
            .map(|s| s.split_once("[STDOUT]: ").map_or(s, |(_, tail)| tail))
            .filter(|line| self.prefixes.iter().any(|p| line.starts_with(p)))
            .collect();
        ensure!(
            actual == self.lines,
            "expected {:?}, got {actual:?}",
            self.lines
        );
        Ok(())
    }
}

pub fn launch(
    tools: &Tools,
    project: &Project,
    jar: &Path,
    side: &str,
    test: bool,
    renderer: Option<&str>,
) -> Result<()> {
    let root = project
        .target
        .join("loom")
        .join(project.package.name.as_str());
    let instance = renderer.map_or_else(|| side.to_owned(), |backend| format!("{side}-{backend}"));
    let game_dir = root
        .join(if test { "tests" } else { "run" })
        .join(&instance);
    fs::create_dir_all(&game_dir)?;
    if let Some(backend) = renderer {
        ensure!(
            test && side == "client" && matches!(backend, "opengl" | "vulkan"),
            "invalid client test renderer"
        );
        // Never touch a normal client or its options.
        put(
            &game_dir.join("options.txt"),
            format!("version:999999\npreferredGraphicsBackend:\"{backend}\"\n").as_bytes(),
        )?;
    }
    let mut cmd = gradle(tools, &root)?;
    cmd.arg(if side == "client" {
        "fabricClient"
    } else {
        "fabricServer"
    })
    .arg(format!("-PmodJar={}", jar.display()))
    .arg(format!("-PgameDir={}", game_dir.display()));
    if !test {
        return run(&mut cmd);
    }
    let test_path = project.package.metadata["fabric"]
        .get("gametests")
        .map(|path| {
            path.as_str()
                .context("metadata.fabric.gametests must name a test directory")
        })
        .transpose()?;
    let tests = project
        .package
        .manifest_path
        .parent()
        .context("invalid package path")?
        .as_std_path()
        .join(test_path.unwrap_or("gametests"));
    if test_path.is_some() {
        ensure!(
            tests.join("resources/fabric.mod.json").is_file(),
            "missing GameTest manifest in {}",
            tests.display()
        );
    }
    let config = tests.join("resources/fabric.mod.json");
    let entry = if side == "client" {
        "fabric-client-gametest"
    } else {
        "fabric-gametest"
    };
    let custom = config.is_file()
        && serde_json::from_slice::<serde_json::Value>(&fs::read(config)?)?["entrypoints"][entry]
            .is_array();
    let sources = if custom {
        tests.clone()
    } else {
        default_tests(&root)?
    };
    cmd.arg("-PgameTest")
        .arg(format!("-PtestSources={}", sources.display()));
    let logfile = game_dir.join("test.log");
    let mut log = File::create(&logfile)?;
    let mut child = cmd.stdout(Stdio::piped()).spawn()?;
    let mut output = String::new();
    for line in BufReader::new(child.stdout.take().context("missing game output")?).lines() {
        let line = line?;
        writeln!(log, "{line}")?;
        println!("{line}");
        output.push_str(&line);
        output.push('\n');
    }
    ensure!(
        child.wait()?.success(),
        "Fabric {side} test failed, see {}",
        logfile.display()
    );
    if let Some(backend) = renderer {
        ensure!(
            output
                .to_ascii_lowercase()
                .contains(&format!("using graphics backend {backend},")),
            "Minecraft did not activate the requested {backend} backend"
        );
    }
    if !custom {
        let marker = format!("RUST_FABRIC_{}_OK", side.to_uppercase());
        ensure!(
            output.contains(&marker),
            "no completed Fabric {side} GameTest"
        );
    }
    let requested = tests.join(format!("{instance}-output.json"));
    let assertions = if requested.is_file() {
        requested
    } else {
        tests.join(format!("{side}-output.json"))
    };
    if assertions.is_file() {
        serde_json::from_slice::<Assertions>(&fs::read(assertions)?)?.check(&output)?;
    }
    println!("Fabric {side} tests passed. Log at {}", logfile.display());
    Ok(())
}

pub fn merged_jar(tools: &Tools) -> Result<PathBuf> {
    let cache = std::env::current_dir()?.join("target/fabric/bindings");
    let inputs = cache.join("inputs.json");
    let read = || -> Result<PathBuf> {
        let value: serde_json::Value = serde_json::from_slice(&fs::read(&inputs)?)?;
        Ok(PathBuf::from(
            value["game"].as_str().context("missing merged classes")?,
        ))
    };
    if let Ok(path) = read()
        && path.is_file()
        && path
            .to_string_lossy()
            .contains(crate::tools::versions()["minecraft"])
    {
        return Ok(path);
    }
    run(gradle(tools, &cache)?
        .arg("bindingInputs")
        .arg(format!(
            "-PbindingModules={}",
            fabric_codegen::modules().join(",")
        ))
        .arg(format!("-PbindingInputsFile={}", inputs.display()))
        .stdout(Stdio::null()))?;
    read()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_duplicate_or_missing_output() {
        let expectations = Assertions {
            prefixes: vec!["Slot ".into()],
            lines: vec!["Slot 3".into()],
        };
        assert!(
            expectations
                .check("noise\n[client] [STDOUT]: Slot 3\n")
                .is_ok()
        );
        assert!(expectations.check("Slot 3\nSlot 3").is_err());
        assert!(expectations.check("noise").is_err());
    }
}
