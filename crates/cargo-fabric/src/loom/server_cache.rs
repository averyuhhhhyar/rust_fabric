//! Optional reuse of verified inputs for disposable dedicated server tests.
use super::put;
use anyhow::{Result, ensure};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::Command,
};

pub(super) fn configured(
    test: bool,
    side: &str,
    value: Option<OsString>,
) -> Result<Option<PathBuf>> {
    let Some(value) = value.filter(|_| test && side == "server") else {
        return Ok(None);
    };
    // TODO: Validate POSIX ownership, mode, locking and atomic moves on macOS.
    // Windows needs equivalent ACL checks and tests for open-file replacement.
    ensure!(
        cfg!(target_os = "linux"),
        "RUST_FABRIC_TEST_SERVER_CACHE currently requires Linux"
    );
    let path = PathBuf::from(value);
    ensure!(
        path.is_absolute() && path.is_dir() && path.to_str().is_some(),
        "RUST_FABRIC_TEST_SERVER_CACHE must be an absolute UTF-8 path to an existing directory"
    );
    Ok(Some(path))
}

pub(super) fn write_inputs(root: &Path) -> Result<()> {
    put(
        &root.join("versions/26.4.1-server.json"),
        include_bytes!("../../../../versions/26.4.1-server.json"),
    )?;
    put(
        &root.join("java/shared-server.gradle"),
        include_bytes!("../../../../java/shared-server.gradle"),
    )
}

pub(super) fn prepare(root: &Path, cmd: &mut Command, cache: &Path) -> Result<()> {
    write_inputs(root)?;
    cmd.arg(format!("-PrustFabricSharedServer={}", cache.display()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_only_to_server_tests() -> Result<()> {
        assert_eq!(configured(true, "server", None)?, None);
        for (test, side) in [(false, "server"), (true, "client"), (false, "client")] {
            assert_eq!(configured(test, side, Some("invalid".into()))?, None);
        }
        assert!(configured(true, "server", Some("relative".into())).is_err());
        Ok(())
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn shared_cache_is_a_single_child_argument() -> Result<()> {
        use anyhow::Context;

        let temp = tempfile::tempdir()?;
        let root = temp.path().join("project");
        let cache = temp.path().join("cache space");
        let configure = || configured(true, "server", Some(cache.clone().into_os_string()));
        assert!(configure().is_err());
        std::fs::create_dir(&cache)?;
        let mut cmd = Command::new("gradle");
        prepare(&root, &mut cmd, &configure()?.context("missing cache")?)?;
        let arg = format!("-PrustFabricSharedServer={}", cache.display());
        assert!(cmd.get_args().eq([std::ffi::OsStr::new(&arg)]));
        assert!(root.join("java/shared-server.gradle").is_file());
        assert!(root.join("versions/26.4.1-server.json").is_file());
        Ok(())
    }
}

#[cfg(all(test, target_os = "linux"))]
#[test]
#[ignore = "resolves the pinned offline Loom inputs without starting the game"]
fn checked_shared_server_cache() -> Result<()> {
    use crate::tools::{Tools, file_hash};
    use anyhow::Context;
    use std::{
        fs,
        os::unix::fs::{DirBuilderExt, MetadataExt, symlink},
    };

    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let cache = root.join("cache");
    let game = root.join("test world");
    fs::DirBuilder::new().mode(0o700).create(&cache)?;
    fs::create_dir(cache.join("nested"))?;
    symlink(cache.join("nested"), &game)?;
    let tools = Tools::new(true)?;
    let invoke = |cmd: &mut Command, error: Option<&str>| -> Result<()> {
        let output = cmd.output()?;
        let logs = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(output.status.success(), error.is_none(), "{logs}");
        if let Some(message) = error {
            assert!(logs.contains(message), "{logs}");
        }
        Ok(())
    };

    // No server script or pin file is present yet. An accidental client
    // property must be rejected without configuring the server cache.
    let mut client = super::gradle(&tools, root)?;
    client
        .args([
            "fabricClient",
            "--dry-run",
            "-PgameTest",
            "-PmodJar=unused.jar",
            "-PrustFabricSharedServer=invalid",
        ])
        .arg(format!("-PgameDir={}", game.display()));
    invoke(&mut client, Some("requires a single dedicated test task"))?;

    let command = |mode: &str| -> Result<Command> {
        let mut cmd = super::gradle(&tools, root)?;
        prepare(root, &mut cmd, &cache)?;
        cmd.args(["prepareServerCache", mode, "-PmodJar=unused.jar"])
            .arg(format!("-PgameDir={}", game.display()));
        Ok(cmd)
    };
    let mut cmd = command("-PgameTest")?;
    let mut run = |error| invoke(&mut cmd, error);
    run(Some("test profile must be separate directories"))?;
    fs::remove_file(&game)?;
    fs::create_dir(&game)?;
    run(None)?;
    let pins: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("versions/26.4.1-server.json"))?)?;
    let digest = pins["server"].as_str().context("missing server digest")?;
    let member = cache
        .join(format!("server-v1-{digest}"))
        .join("versions/26.4.1/server-26.4.1.jar");
    let hash = file_hash(&member)?;
    let first = member.metadata()?;
    invoke(&mut command("-PtestHost=dedicated")?, None)?;
    run(None)?;
    assert_eq!(first.ino(), member.metadata()?.ino());
    assert_eq!(first.modified()?, member.metadata()?.modified()?);
    let saved = root.join("original.jar");
    fs::rename(&member, &saved)?;
    symlink(&saved, &member)?;
    run(Some("Expected a regular server input"))?;
    fs::remove_file(&member)?;
    fs::write(&member, b"wrong")?;
    run(Some("Invalid SHA-256"))?;
    fs::remove_file(&member)?;
    run(None)?;
    assert_eq!(file_hash(&member)?, hash);

    let launcher = game.join(".fabric/server/fabric-loader-server-0.20.1-minecraft-26.4.1.jar");
    fs::write(&launcher, b"wrong")?;
    run(Some("Invalid SHA-256"))?;
    Ok(())
}
