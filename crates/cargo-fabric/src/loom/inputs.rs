//! The parser and the static coverage scanner share one immutable set of
//! sources and bytecode. Neither consumes paths from Gradle before validation.
mod normalize;
#[cfg(test)]
mod tests;

use crate::tools::{Tools, digest, file_hash, run, staging};
use anyhow::{Context, Result, ensure};
use fabric_codegen::{BindingInputs, BindingModule};
use normalize::Archive;
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    process::Stdio,
};

const PINS: &str = include_str!("../../../../versions/26.4.1-bindings.json");

#[derive(Deserialize)]
struct Pins {
    game: Archive,
    game_sources: Archive,
    modules: BTreeMap<String, Artifacts>,
}

#[derive(Deserialize)]
struct Artifacts {
    version: String,
    classes: String,
    sources: String,
}

fn key() -> String {
    // Every byte consumed by the parser is pinned. A projection change that
    // keeps the same modules must re-run codegen but can reuse these inputs.
    format!("bindings-v1-{}", digest(PINS.as_bytes()))
}

fn matches(path: &Path, pin: &str) -> Result<bool> {
    match path.symlink_metadata() {
        Ok(m) => Ok(m.is_file() && file_hash(path)? == pin),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

impl Pins {
    fn current() -> Result<Self> {
        ensure!(
            crate::tools::versions()["minecraft"] == "26.4.1",
            "select a binding input manifest for this Minecraft version"
        );
        let pins: Self = serde_json::from_str(PINS)?;
        ensure!(
            pins.modules.keys().eq(fabric_codegen::modules().iter()),
            "binding module selection changed, update the version's binding input hashes"
        );
        Ok(pins)
    }

    fn paths(&self, root: &Path) -> BindingInputs {
        let game = format!("minecraft-merged-{}", crate::tools::versions()["minecraft"]);
        BindingInputs {
            game: root.join(format!("{game}.jar")),
            game_sources: root.join(format!("{game}-sources.jar")),
            modules: self
                .modules
                .iter()
                .map(|(name, pin)| {
                    let stem = format!("{name}-{}", pin.version);
                    (
                        name.clone(),
                        BindingModule {
                            classes: root.join(format!("{stem}.jar")),
                            sources: root.join(format!("{stem}-sources.jar")),
                        },
                    )
                })
                .collect(),
        }
    }

    fn directory_present(root: &Path) -> Result<bool> {
        match root.symlink_metadata() {
            Ok(m) => ensure!(m.is_dir(), "invalid binding input directory"),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e.into()),
        }
        Ok(true)
    }

    // Coverage reads only the normalized game bytecode. Never use the
    // worktree input list or its unchecked paths to satisfy this lookup.
    fn cached_game(&self, root: &Path) -> Result<Option<PathBuf>> {
        if !Self::directory_present(root)? {
            return Ok(None);
        }
        let game = self.paths(root).game;
        Ok(matches(&game, &self.game.digest)?.then_some(game))
    }

    fn valid(&self, root: &Path) -> Result<bool> {
        if !Self::directory_present(root)? {
            return Ok(false);
        }
        let paths = self.paths(root);
        for (name, module) in paths.modules {
            let pin = &self.modules[&name];
            if !matches(&module.classes, &pin.classes)? || !matches(&module.sources, &pin.sources)?
            {
                return Ok(false);
            }
        }
        Ok(matches(&paths.game, &self.game.digest)?
            && matches(&paths.game_sources, &self.game_sources.digest)?)
    }

    fn import(&self, raw: &Path, dest: &Path) -> Result<()> {
        let meta = raw.symlink_metadata()?;
        ensure!(
            meta.is_file() && meta.len() <= 1024 * 1024,
            "invalid Loom input list"
        );
        let from: BindingInputs = serde_json::from_slice(&fs::read(raw)?)?;
        ensure!(
            from.modules.keys().eq(self.modules.keys()),
            "unexpected Fabric modules"
        );
        let paths = self.paths(dest);
        for (name, module) in from.modules {
            let pin = &self.modules[&name];
            let target = &paths.modules[&name];
            for (src, to, hash) in [
                (&module.classes, &target.classes, &pin.classes),
                (&module.sources, &target.sources, &pin.sources),
            ] {
                ensure!(
                    matches(src, hash)?,
                    "unexpected {} archive for {name} {}",
                    src.display(),
                    pin.version
                );
                fs::copy(src, to)?;
            }
        }
        self.game.normalize(&from.game, &paths.game)?;
        self.game_sources
            .normalize(&from.game_sources, &paths.game_sources)?;
        ensure!(
            self.valid(dest)?,
            "normalized Loom artifacts differ from the pinned version"
        );
        Ok(())
    }
}

pub(super) fn cached_game(home: &Path) -> Result<Option<PathBuf>> {
    Pins::current()?.cached_game(&home.join(key()))
}

pub(crate) fn verify(root: &Path) -> Result<bool> {
    let dir = root.join(key());
    if let Err(e) = dir.symlink_metadata() {
        if e.kind() == io::ErrorKind::NotFound {
            return Ok(false);
        }
        return Err(e.into());
    }
    ensure!(
        Pins::current()?.valid(&dir)?,
        "invalid shared binding inputs at {}",
        dir.display()
    );
    Ok(true)
}

fn assemble(
    pins: &Pins,
    home: &Path,
    inputs: &Path,
    resolve: impl FnOnce(&Path) -> Result<PathBuf>,
) -> Result<BindingInputs> {
    let dir = staging::publish_checked(
        home,
        &key(),
        |dir| pins.valid(dir),
        |stage| {
            let out = stage.join("verified");
            fs::create_dir(&out)?;
            // One-time migration from earlier versions. Invalid or incomplete
            // locally generated paths are never included in a published manifest.
            if inputs.is_file() && pins.import(inputs, &out).is_ok() {
                return Ok(out);
            }
            let raw = resolve(stage)?;
            pins.import(&raw, &out)
                .context("validating inputs produced by Fabric Loom")?;
            Ok(out)
        },
    )?;
    let paths = pins.paths(&dir);
    super::put(inputs, &serde_json::to_vec(&paths)?)?;
    Ok(paths)
}

pub(super) fn prepare(tools: &Tools, inputs: &Path) -> Result<BindingInputs> {
    assemble(&Pins::current()?, &tools.root, inputs, |stage| {
        let file = stage.join("resolved.json");
        run(super::gradle(tools, stage)?
            .arg("bindingInputs")
            .arg(format!(
                "-PbindingModules={}",
                fabric_codegen::modules().join(",")
            ))
            .arg(format!("-PbindingInputsFile={}", file.display()))
            .stdout(Stdio::null()))?;
        Ok(file)
    })
}
