//! Run Fabric's normal dedicated data generator in an isolated profile.
//! Minecraft purges stale output. Never share this directory with source files.
use super::{Project, Tools, gradle, server_cache};
use crate::{
    bridge::VerifiedJar,
    tools::{file_hash, run},
};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
};
use tempfile::tempdir_in;
use zip::ZipArchive;

pub(crate) fn generate(tools: &Tools, project: &Project, jar: &VerifiedJar) -> Result<PathBuf> {
    let mut archive = ZipArchive::new(fs::File::open(jar.path())?)?;
    let mut index = String::new();
    archive.by_name(crate::bridge::DATAGEN_INDEX)
        .context("No Rust server data provider. Call fabric::content::DataGenerator::server_pack() in common initialization.")?
        .read_to_string(&mut index)?;
    let info: Value = serde_json::from_reader(archive.by_name("fabric.mod.json")?)?;
    let owner = info["id"].as_str().context("missing generator mod id")?;
    drop(archive);

    let root = project
        .target
        .join("datagen")
        .join(project.package.name.as_str());
    fs::create_dir_all(&root)?;
    let profile = tempdir_in(&root)?;
    let game = profile.path().join("game");

    fs::create_dir(&game)?;
    let cache = server_cache::configured(
        true,
        "server",
        std::env::var_os("RUST_FABRIC_TEST_SERVER_CACHE"),
    )?;
    ensure!(
        !tools.offline || cache.is_some(),
        "Offline datagen needs a prepared dedicated server cache. Set RUST_FABRIC_TEST_SERVER_CACHE to its absolute path."
    );
    let mut command = gradle(tools, profile.path())?;
    command
        .arg("fabricServer")
        .arg(format!("-PmodJar={}", jar.path().display()))
        .arg(format!("-PgameDir={}", game.display()))
        .arg("-PtestHost=dedicated")
        .arg(format!("-PrustFabricDataGen={owner}"));
    if let Some(cache) = cache {
        server_cache::prepare(profile.path(), &mut command, &cache)?;
    }
    run(&mut command)?;
    let pack = game.join("generated");
    check_output(&pack, &index)?;
    let output = tempfile::Builder::new()
        .prefix("export-")
        .tempdir_in(&root)?;
    fs::rename(pack.join("data"), output.path().join("data"))
        .context("publishing checked data pack")?;
    profile
        .close()
        .context("removing temporary data generator profile")?;
    Ok(output.keep())
}

// The verified archive already binds this index to the exact generated assets.
fn check_output(root: &Path, index: &str) -> Result<()> {
    ensure!(!index.is_empty(), "empty data index");
    ensure!(
        root.symlink_metadata()?.is_dir(),
        "expected a generated data directory"
    );
    for line in index.lines() {
        let (hash, name) = line.split_once(' ').context("invalid data index")?;
        ensure!(
            name.starts_with("data/") && name.ends_with(".json"),
            "invalid data name {name}"
        );
        let mut path = root.to_owned();
        for component in Path::new(name).components() {
            ensure!(
                matches!(component, Component::Normal(_)),
                "invalid data path {name}"
            );
            path.push(component);
            let metadata = path
                .symlink_metadata()
                .with_context(|| format!("missing generated data at {name}"))?;
            ensure!(!metadata.is_symlink(), "unexpected symbolic link in {name}");
        }
        ensure!(
            path.is_file() && file_hash(&path)? == hash,
            "incorrect generated data at {name}"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_files_must_match_the_selected_mod() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = "data/minecraft/tags/item/slate.json";
        let index = format!("{} {path}\n", crate::tools::digest(b"{}"));
        let root = tmp.path();
        let out = root.join(path);
        fs::create_dir_all(out.parent().unwrap())?;
        assert!(check_output(root, &index).is_err());
        fs::write(&out, b"{}")?;
        check_output(root, &index)?;
        assert!(check_output(root, &index.replace("data/", "data/../data/")).is_err());
        fs::write(&out, b"changed")?;
        assert!(check_output(root, &index).is_err());
        Ok(())
    }

    // TODO: Verify junction and directory symlink handling on Windows with link permissions.
    #[cfg(unix)]
    #[test]
    fn reject_output_path_aliases() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        fs::create_dir(root.join("other"))?;
        fs::write(root.join("other/file.json"), b"{}")?;
        std::os::unix::fs::symlink("other", root.join("data"))?;
        let index = format!("{} data/file.json\n", crate::tools::digest(b"{}"));
        assert!(check_output(root, &index).is_err());
        Ok(())
    }
}
