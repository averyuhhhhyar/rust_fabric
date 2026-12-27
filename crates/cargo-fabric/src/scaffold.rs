use anyhow::{Context, Result, ensure};
use heck::ToUpperCamelCase;
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};
use toml_edit::{Array, DocumentMut, InlineTable, Item, Table, Value, value};

const SKILL: &str = include_str!("../templates/SKILL.md.in");
const UI: &str = include_str!("../templates/openai.yaml.in");
const MINECRAFT_FEATURE: &str = "mc-26-4-1";

pub fn skill(root: &Path, force: bool) -> Result<()> {
    let dir = root.join(".agents/skills/cargo-fabric");
    for (name, template) in [("SKILL.md", SKILL), ("agents/openai.yaml", UI)] {
        let path = dir.join(name);
        if path.exists() && !force {
            if fs::read_to_string(&path)? != template {
                eprintln!(
                    "Keeping edited {} (use skill --force to replace it)",
                    path.display()
                );
            }
            continue;
        }
        fs::create_dir_all(path.parent().context("invalid skill path")?)?;
        fs::write(path, template)?;
    }
    println!("Cargo Fabric skill at {}", dir.display());
    Ok(())
}

pub fn init(
    root: &Path,
    name: Option<&str>,
    fabric: Option<&Path>,
    new: bool,
    offline: bool,
) -> Result<()> {
    ensure!(
        !new || !root.exists(),
        "{} already exists, use init",
        root.display()
    );
    fs::create_dir_all(root)?;
    let root = root.canonicalize()?;
    let manifest = root.join("Cargo.toml");
    let creating = !manifest.exists();
    let mut doc = if !creating {
        fs::read_to_string(&manifest)?.parse::<DocumentMut>()?
    } else {
        DocumentMut::new()
    };
    ensure!(
        !doc.contains_key("workspace") || doc.contains_key("package"),
        "choose a mod crate inside this virtual workspace"
    );
    let existing = doc
        .get("package")
        .and_then(|p| p.get("name"))
        .and_then(Item::as_str);
    let name = name
        .or(existing)
        .or_else(|| root.file_name()?.to_str())
        .context("pass --name")?
        .to_owned();
    ensure!(
        existing.is_none_or(|old| old == name),
        "existing package has a different name"
    );
    ensure!(
        name.starts_with(|c: char| c.is_ascii_alphabetic())
            && (2..=64).contains(&name.len())
            && name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_'),
        "expected a Cargo package name starting with an ASCII letter"
    );
    if !doc.contains_key("package") {
        doc["package"] = Item::Table(Table::new());
        doc["package"]["name"] = value(&name);
        doc["package"]["version"] = value("0.1.0");
    }
    if doc["package"]
        .get("edition")
        .is_none_or(|e| e.as_str().is_some_and(|s| s != "2024"))
    {
        doc["package"]["edition"] = value("2024");
    }
    for table in ["lib", "dependencies"] {
        if !doc.contains_key(table) {
            doc[table] = Item::Table(Table::new());
        }
        ensure!(doc[table].is_table_like(), "expected a table for {table}");
    }
    let lib = doc
        .get("lib")
        .and_then(|l| l.get("path"))
        .and_then(Item::as_str)
        .unwrap_or("src/lib.rs")
        .to_owned();
    let mut types = doc
        .get("lib")
        .and_then(|l| l.get("crate-type"))
        .and_then(Item::as_array)
        .cloned()
        .unwrap_or_default();
    if !types.iter().any(|v| v.as_str() == Some("cdylib")) {
        types.push("cdylib");
        doc["lib"]["crate-type"] = value(types);
    }
    if doc
        .get("dependencies")
        .and_then(|d| d.get("fabric"))
        .is_none()
    {
        let framework = fabric
            .map(PathBuf::from)
            .or_else(|| env::var_os("RUST_FABRIC_PATH").map(PathBuf::from))
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../fabric"))
            .canonicalize()
            .context("pass --fabric-path pointing to the fabric crate")?;
        ensure!(
            framework.join("Cargo.toml").is_file(),
            "no fabric crate at {}",
            framework.display()
        );
        let path = pathdiff::diff_paths(&framework, &root).unwrap_or(framework);
        let mut dep = InlineTable::new();
        dep.insert("path", Value::from(path.to_string_lossy().as_ref()));
        doc["dependencies"]["fabric"] = value(dep);
    }
    enable_version(&mut doc["dependencies"]["fabric"])?;
    if !doc.contains_key("lints") {
        let mut lints = Table::new();
        lints.set_implicit(true);
        doc["lints"] = Item::Table(lints);
        doc["lints"]["rust"] = Item::Table(Table::new());
        doc["lints"]["rust"]["warnings"] = value("deny");
    }
    let src = root.join(lib);
    if !src.exists() {
        ensure!(
            src.starts_with(&root)
                && !src
                    .components()
                    .any(|c| c == std::path::Component::ParentDir),
            "refusing to create source outside the package"
        );
        fs::create_dir_all(src.parent().context("invalid source path")?)?;
        let ty = name.to_upper_camel_case();
        let ty = if ty == "Self" {
            "SelfMod".to_owned()
        } else {
            ty
        };
        let template = include_str!("../templates/mod.rs").replace("ExampleMod", &ty);
        fs::File::create_new(src)?.write_all(template.as_bytes())?;
    } else {
        println!(
            "Preserving {}. Check that it declares one Fabric mod.",
            src.display()
        );
    }
    fs::write(&manifest, doc.to_string())?;
    // Respect an ancestor workspace's member globs. A new standalone crate
    // outside those globs needs its own workspace boundary.
    if creating
        && root
            .ancestors()
            .skip(1)
            .any(|p| p.join("Cargo.toml").is_file())
    {
        let located = crate::tools::rust_command("cargo", offline)
            .current_dir(&root)
            .args(["locate-project", "--workspace"])
            .output()?;
        if !located.status.success() {
            doc["workspace"] = Item::Table(Table::new());
            fs::write(manifest, doc.to_string())?;
        }
    }
    let config = root.join(".cargo/config.toml");
    if !config.exists() && !root.join(".cargo/config").exists() {
        fs::create_dir_all(root.join(".cargo"))?;
        fs::write(
            config,
            "[build]\nrustflags = [\"-C\", \"target-cpu=native\"]\n",
        )?;
    }
    if !root.join(".gitignore").exists() {
        fs::write(root.join(".gitignore"), "/target\n")?;
    }
    if !root.ancestors().any(|dir| dir.join(".git").exists()) {
        init_git(&root)?;
    }
    skill(&root, false)?;
    println!("Initialized {name} in {}", root.display());
    Ok(())
}

fn init_git(root: &Path) -> Result<()> {
    // A linked worktree's pre-commit hook exports GIT_DIR and other local
    // variables. Inheriting them makes git init target the caller's repository,
    // even after changing the working directory to the new mod.
    let local = Command::new("git")
        .args(["rev-parse", "--local-env-vars"])
        .output()?;
    ensure!(
        local.status.success(),
        "git rev-parse --local-env-vars failed"
    );
    let mut git = Command::new("git");
    for key in std::str::from_utf8(&local.stdout)?.lines() {
        git.env_remove(key);
    }
    let status = git.current_dir(root).args(["init", "-q"]).status()?;
    ensure!(status.success(), "git init failed");
    Ok(())
}

fn enable_version(dependency: &mut Item) -> Result<()> {
    if let Some(version) = dependency.as_str() {
        let mut table = InlineTable::new();
        table.insert("version", Value::from(version));
        *dependency = value(table);
    }
    ensure!(
        dependency.is_table_like(),
        "expected a fabric dependency table"
    );
    if dependency.get("features").is_none() {
        dependency["features"] = value(Array::new());
    }
    let features = dependency["features"]
        .as_array_mut()
        .context("expected fabric.features to be an array")?;
    for feature in features.iter().filter_map(Value::as_str) {
        ensure!(
            !feature.starts_with("mc-") || feature == MINECRAFT_FEATURE,
            "existing Minecraft feature {feature} conflicts with {MINECRAFT_FEATURE}"
        );
    }
    if !features
        .iter()
        .any(|f| f.as_str() == Some(MINECRAFT_FEATURE))
    {
        features.push(MINECRAFT_FEATURE);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn standalone_skill_keeps_edits_unless_forced() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        skill(root, false)?;
        let file = root.join(".agents/skills/cargo-fabric/SKILL.md");
        fs::write(&file, "edited")?;
        skill(root, false)?;
        assert_eq!(fs::read_to_string(&file)?, "edited");
        skill(root, true)?;
        assert_eq!(fs::read_to_string(file)?, SKILL);
        assert!(!root.join("Cargo.toml").exists());
        Ok(())
    }
    #[test]
    fn init_preserves_user_code_and_installs_skill() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        fs::create_dir(root.join("src"))?;
        fs::write(root.join("src/lib.rs"), "// existing")?;
        fs::write(
            root.join("Cargo.toml"),
            "[package]\nname='test-mod'\nversion='0.2.0'\n",
        )?;
        init(root, None, None, false, true)?;
        let first = fs::read_to_string(root.join("Cargo.toml"))?;
        init(root, None, None, false, true)?;
        assert_eq!(fs::read_to_string(root.join("Cargo.toml"))?, first);
        assert_eq!(fs::read_to_string(root.join("src/lib.rs"))?, "// existing");
        assert_eq!(
            fs::read_to_string(root.join(".agents/skills/cargo-fabric/SKILL.md"))?,
            SKILL
        );
        Ok(())
    }

    #[test]
    fn selects_version_on_existing_dependency_without_replacing_it() -> Result<()> {
        let mut doc = "[dependencies]\nfabric = { workspace = true, features = ['custom'] }"
            .parse::<DocumentMut>()?;
        let dep = &mut doc["dependencies"]["fabric"];
        enable_version(dep)?;
        enable_version(dep)?;
        assert_eq!(dep["workspace"].as_bool(), Some(true));
        assert_eq!(dep["features"].as_array().unwrap().len(), 2);
        assert_eq!(dep["features"][0].as_str(), Some("custom"));
        assert_eq!(dep["features"][1].as_str(), Some(MINECRAFT_FEATURE));
        dep["features"] = value(Array::from_iter(["mc-other"]));
        assert!(enable_version(dep).is_err());
        Ok(())
    }

    #[test]
    fn new_crate_respects_parent_workspace_membership() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let parent = temp.path().join("Cargo.toml");
        let original = "[workspace]\nmembers = ['mod-*']\nresolver = '3'\n";
        fs::write(&parent, original)?;
        fs::create_dir(temp.path().join(".git"))?;
        for (name, standalone) in [("mod-member", false), ("standalone", true)] {
            let root = temp.path().join(name);
            init(&root, None, None, true, true)?;
            let doc = fs::read_to_string(root.join("Cargo.toml"))?.parse::<DocumentMut>()?;
            assert_eq!(doc.contains_key("workspace"), standalone);
        }
        assert_eq!(fs::read_to_string(parent)?, original);
        Ok(())
    }
}
