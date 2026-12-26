//! Exercise the user runner contract as a subprocess without starting a JVM.
#![cfg(target_os = "linux")]

use std::{collections::BTreeMap, fs, os::unix::fs::PermissionsExt, process::Command};

#[test]
fn game_runner_delegates_once_with_original_arguments_and_propagates_failure() -> anyhow::Result<()>
{
    let temp = tempfile::tempdir()?;
    let root = temp.path().canonicalize()?;
    let project = root.join("test mod");
    fs::create_dir(&project)?;
    let manifest = project.join("Cargo.toml");
    fs::write(&manifest, "invalid manifest")?;
    let config = root.join("config/rust-fabric");
    fs::create_dir_all(&config)?;
    let runner = root.join("sample runner");
    let log = root.join("args");
    fs::write(
        &runner,
        r#"#!/bin/sh
set -eu
test "$0" = "$RUST_FABRIC_ACTIVE_GAME_RUNNER"
test "$2" = --
test ! -e "$LOG"
printf '%s\n' "$@" > "$LOG"
shift 2
exec "$@"
"#,
    )?;
    fs::set_permissions(&runner, fs::Permissions::from_mode(0o700))?;
    fs::write(
        config.join("game-runners.json"),
        serde_json::to_vec(&BTreeMap::from([(&project, &runner)]))?,
    )?;

    let cli = env!("CARGO_BIN_EXE_cargo-fabric");
    let invoke = || {
        let mut cmd = Command::new(cli);
        cmd.current_dir(&root)
            .env_remove("RUST_FABRIC_ACTIVE_GAME_RUNNER")
            .env("RUST_FABRIC_HOME", root.join("cache"))
            .env("XDG_CONFIG_HOME", root.join("config"))
            .env("LOG", &log)
            .args(["fabric", "--offline"]);
        cmd
    };
    let probe = invoke()
        .current_dir(&project)
        .args(["doctor", "--print", "game-runner"])
        .output()?;
    assert!(probe.status.success());
    assert_eq!(
        String::from_utf8(probe.stdout)?.trim(),
        runner.to_str().unwrap()
    );
    assert!(!log.exists());

    let args = [
        "test",
        "--client",
        "--server",
        "--manifest-path",
        "test mod/Cargo.toml",
    ];
    let result = invoke().args(args).output()?;
    assert!(!result.status.success());
    assert!(
        String::from_utf8_lossy(&result.stderr).contains("Cargo.toml"),
        "{result:?}"
    );
    let log = fs::read_to_string(log)?;
    let mut lines = log.lines();
    assert_eq!(lines.next(), Some("game"));
    assert_eq!(lines.next(), Some("--"));
    assert_eq!(
        fs::canonicalize(lines.next().unwrap())?,
        fs::canonicalize(cli)?
    );
    assert_eq!(
        lines.collect::<Vec<_>>(),
        ["--offline"].into_iter().chain(args).collect::<Vec<_>>()
    );
    Ok(())
}
