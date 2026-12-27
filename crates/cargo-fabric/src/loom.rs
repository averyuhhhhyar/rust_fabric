//! Managed Gradle is used only for generating bindings and launching games.
pub(crate) mod datagen;
pub(crate) mod inputs;
#[cfg(test)]
mod offline_tests;
mod server_cache;

use crate::{
    native::Project,
    tools::{Tools, run, run_piped},
};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
    fs::{self, File},
    io::{self, BufRead, Write},
    path::{Path, PathBuf},
    process::Command,
};

fn put(path: &Path, contents: &[u8]) -> Result<()> {
    fs::create_dir_all(path.parent().context("missing parent directory")?)?;
    fabric_codegen::write_if_changed(path, contents)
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
    let resolved = inputs::prepare(tools, &inputs)?;
    let statics = crate::coverage::signatures(tools)?;
    fabric_codegen::generate_with_statics(
        resolved,
        &inputs.with_extension("report.json"),
        &out,
        Some(&statics),
        check,
    )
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

fn game_directory(
    root: &Path,
    package: &str,
    instance: &str,
    test: bool,
    test_root: Option<PathBuf>,
) -> Result<PathBuf> {
    if !test {
        return Ok(root.join("run").join(instance));
    }
    let Some(path) = test_root else {
        return Ok(root.join("tests").join(instance));
    };
    ensure!(path.is_absolute(), "RUST_FABRIC_TEST_ROOT must be absolute");
    Ok(path.join(package).join(instance))
}

fn prepare_game_directory(game: &Path, offline_stock_server: bool) -> Result<()> {
    if offline_stock_server {
        ensure!(
            game.join(".fabric/server").is_dir(),
            "Incomplete offline Fabric server profile at {}. Prepare it once without --offline or use the shared server test cache.",
            game.display()
        );
    } else {
        fs::create_dir_all(game)?;
    }
    Ok(())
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
    let server_cache = server_cache::configured(
        test,
        side,
        std::env::var_os("RUST_FABRIC_TEST_SERVER_CACHE"),
    )?;
    let instance = renderer.map_or_else(|| side.to_owned(), |backend| format!("{side}-{backend}"));
    // Isolate different launch manifests but keep the same output assertions.
    let profile = if server_cache.is_some() {
        "server-shared"
    } else {
        &instance
    };
    let game_dir = game_directory(
        &root,
        project.package.name.as_str(),
        profile,
        test,
        std::env::var_os("RUST_FABRIC_TEST_ROOT").map(PathBuf::from),
    )?;
    let offline_stock_server = tools.offline && side == "server" && server_cache.is_none();
    prepare_game_directory(&game_dir, offline_stock_server)?;
    if offline_stock_server {
        server_cache::write_inputs(&root)?;
    }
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
    if let Some(cache) = server_cache {
        server_cache::prepare(&root, &mut cmd, &cache)?;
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
    // Keep prior evidence intact when the server installation fails
    // preflight. The complete transcript is already collected for assertions.
    let mut log = (!offline_stock_server)
        .then(|| File::create(&logfile))
        .transpose()?;
    let (status, output) = run_piped(&mut cmd, |reader| {
        let mut output = String::new();
        for line in reader.lines() {
            let line = line?;
            if let Some(log) = &mut log {
                writeln!(log, "{line}")?;
            }
            writeln!(io::stdout(), "{line}")?;
            output.push_str(&line);
            output.push('\n');
        }
        Ok(output)
    })?;
    let logfile = if offline_stock_server && !status.success() {
        root.join("offline-server-failure.log")
    } else {
        logfile
    };
    if offline_stock_server {
        put(&logfile, output.as_bytes())?;
    }
    ensure!(
        status.success(),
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
    if let Some(game) = inputs::cached_game(&tools.root)? {
        return Ok(game);
    }
    let inputs = std::env::current_dir()?.join("target/fabric/bindings/inputs.json");
    Ok(inputs::prepare(tools, &inputs)?.game)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_root_only_redirects_game_tests() -> Result<()> {
        let root = Path::new("loom/sample");
        let scratch = std::env::current_dir()?;
        let custom = || Some(scratch.clone());
        assert_eq!(
            game_directory(root, "sample", "server", false, custom())?,
            root.join("run/server")
        );
        assert_eq!(
            game_directory(root, "sample", "server", true, None)?,
            root.join("tests/server")
        );
        for instance in ["server", "client", "client-vulkan"] {
            assert_eq!(
                game_directory(root, "sample", instance, true, custom())?,
                scratch.join("sample").join(instance)
            );
        }
        assert!(game_directory(root, "sample", "server", true, Some("rel".into())).is_err());
        Ok(())
    }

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
