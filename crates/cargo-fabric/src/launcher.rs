//! Optional per-workspace game runner. Only user configuration may select
//! an executable. In particular, a mod's Cargo metadata cannot set one.
use crate::Action;
use anyhow::{Context, Result, ensure};
use directories::ProjectDirs;
use std::{
    collections::BTreeMap,
    env,
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

fn game(action: &Action) -> Option<(&str, Option<&Path>)> {
    match action {
        Action::Run { side, selection } => Some((side, selection.manifest_path.as_deref())),
        Action::Test {
            client,
            server,
            selection,
            ..
        } => {
            let side = match (*client, *server) {
                (true, true) => "game",
                (true, false) => "client",
                (false, true) => "server",
                _ => return None,
            };
            Some((side, selection.manifest_path.as_deref()))
        }
        _ => None,
    }
}

fn lookup(file: &Path, project: &Path) -> Result<Option<PathBuf>> {
    let bytes = match fs::read(file) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).context("reading game runners"),
    };
    let mut rules: BTreeMap<PathBuf, PathBuf> = serde_json::from_slice(&bytes)
        .with_context(|| format!("invalid runner map {}", file.display()))?;
    let project = project.canonicalize()?;
    let runner = project.ancestors().find_map(|path| rules.remove(path));
    if let Some(program) = &runner {
        ensure!(
            program.is_absolute(),
            "game runner must be an absolute path"
        );
    }
    Ok(runner)
}

pub(super) fn configured(project: &Path) -> Result<Option<PathBuf>> {
    let Some(dirs) = ProjectDirs::from("dev", "RustFabric", "rust-fabric") else {
        return Ok(None);
    };
    lookup(&dirs.config_dir().join("game-runners.json"), project)
}

/// Wrap the whole launch, before Cargo, Loom or a test can modify game data.
/// Pass paths and arguments directly. The child parses the same command line.
pub(super) fn command(action: &Action, args: &[OsString]) -> Result<Option<Command>> {
    let Some((side, project)) = game(action) else {
        return Ok(None);
    };
    let Some(runner) = configured(project.unwrap_or(Path::new(".")))? else {
        return Ok(None);
    };
    const ACTIVE: &str = "RUST_FABRIC_ACTIVE_GAME_RUNNER";
    if env::var_os(ACTIVE).as_deref() == Some(runner.as_os_str()) {
        return Ok(None);
    }
    let mut cmd = Command::new(&runner);
    cmd.arg(side)
        .arg("--")
        .arg(env::current_exe()?)
        .args(args)
        .env(ACTIVE, &runner);
    Ok(Some(cmd))
}

/// Let the runner receive signals sent to the CLI pid. No tool files or
/// game resources have been opened at this point.
pub(super) fn run(mut runner: Command) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(runner.exec())
            .with_context(|| format!("starting game runner {:?}", runner.get_program()))
    }
    #[cfg(not(unix))]
    crate::tools::run(&mut runner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Cli;
    use clap::Parser;

    #[test]
    fn only_game_launches_use_the_runner() {
        for (args, expected) in [
            ("run client", Some("client")),
            ("run server", Some("server")),
            ("test --client --server", Some("game")),
            ("test --server", Some("server")),
            ("test --client --renderer vulkan", Some("client")),
            ("test", None),
            ("build", None),
            ("generate --check", None),
        ] {
            let cli = Cli::try_parse_from(std::iter::once("fabric").chain(args.split_whitespace()))
                .unwrap();
            assert_eq!(game(&cli.action).map(|(side, _)| side), expected);
        }
    }

    #[test]
    fn longest_matching_root_wins_and_relative_runners_fail_closed() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let base = temp.path().canonicalize()?;
        let project = base.join("mod");
        let nested = project.join("nested");
        let other = base.join("mod-other");
        for path in [&nested, &other] {
            fs::create_dir_all(path)?;
        }
        let manifest = nested.join("Cargo.toml");
        fs::write(&manifest, [])?;
        let file = base.join("game-runners.json");
        assert!(lookup(&file, &project)?.is_none());
        let parent = base.join("one runner");
        let child = base.join("other runner");
        let rules = BTreeMap::from([(&project, &parent), (&nested, &child)]);
        fs::write(&file, serde_json::to_vec(&rules)?)?;
        assert_eq!(lookup(&file, &manifest)?, Some(child.clone()));
        assert_eq!(lookup(&file, &project)?, Some(parent));
        assert!(lookup(&file, &other)?.is_none());
        fs::write(
            &file,
            serde_json::to_vec(&BTreeMap::from([(&nested, "local")]))?,
        )?;
        assert!(lookup(&file, &manifest).is_err());
        fs::write(&file, "{")?;
        assert!(lookup(&file, &manifest).is_err());
        Ok(())
    }
}
