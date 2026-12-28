use super::*;
use crate::tools::digest;
use serde_json::json;
use std::{
    fs,
    io::{Cursor, Write},
    path::Path,
};
use tempfile::tempdir;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

#[test]
fn absent_selection_has_no_dependencies_or_downloads() -> Result<()> {
    let tmp = tempdir()?;
    let tools = Tools::in_directory(tmp.path(), true)?;
    for sources in [false, true] {
        let supplied = tools.java_provided(&json!({}), sources, false, &[], &[])?;
        assert!(supplied.paths.is_empty());
        assert!(supplied.classes.is_empty());
    }
    assert!(!tools.root.join("downloads").exists());
    Ok(())
}

#[test]
fn profile_adapters_reuse_explicit_game_supplied_authlib() -> Result<()> {
    let tmp = tempdir()?;
    let tools = Tools::in_directory(tmp.path(), true)?;
    let mut implicit = tools.manifest.select_provided(&json!({}), false)?;
    tools.manifest.add_group("authlib", &mut implicit)?;
    let options = json!({"java-provided": ["authlib"]});
    let mut explicit = tools.manifest.select_provided(&options, true)?;
    tools.manifest.add_group("authlib", &mut explicit)?;
    assert_eq!(implicit.len(), 1);
    assert_eq!(explicit.len(), 1);
    assert_eq!(implicit[0].1, explicit[0].1);
    assert!(implicit[0].0.contains("/com/mojang/authlib/"));
    assert!(
        tools
            .java_provided(&json!({}), false, false, &["authlib"], &[])
            .is_err()
    );
    Ok(())
}

#[test]
fn builtin_pack_loader_is_opt_in() -> Result<()> {
    let tmp = tempdir()?;
    let tools = Tools::in_directory(tmp.path(), true)?;
    let mut selected = Vec::new();
    tools
        .manifest
        .add_group("fabric-resource-loader", &mut selected)?;
    assert_eq!(selected.len(), 1);
    let module = "/fabric-resource-loader-v1/";
    assert!(selected[0].0.contains(module));
    assert!(
        !tools
            .manifest
            .classpath
            .iter()
            .any(|dep| dep.0.contains(module))
    );
    Ok(())
}

#[test]
fn datagen_provider_dependencies_are_opt_in_and_deduplicated() -> Result<()> {
    let tmp = tempdir()?;
    let tools = Tools::in_directory(tmp.path(), true)?;
    let mut selected = tools
        .manifest
        .select_provided(&json!({"java-provided":["guava"]}), true)?;
    let count = selected.len();
    for name in ["fabric-datagen", "guava"] {
        tools.manifest.add_group(name, &mut selected)?;
    }
    assert_eq!(selected.len(), count + 1);
    let module = "/fabric-data-generation-api-v1/";
    assert!(selected.last().unwrap().0.contains(module));
    assert!(
        !tools
            .manifest
            .classpath
            .iter()
            .any(|dep| dep.0.contains(module))
    );
    Ok(())
}

#[test]
fn play_only_uses_game_supplied_buffer_classes() -> Result<()> {
    let tmp = tempdir()?;
    let tools = Tools::in_directory(tmp.path(), true)?;
    assert_eq!(tools.manifest.play.len(), 2);
    for pin in &tools.manifest.play {
        assert!(pin.0.contains("/io/netty/netty-"));
        assert!(!tools.manifest.classpath.iter().any(|d| d.1 == pin.1));
    }
    assert!(
        tools
            .java_provided(&json!({}), false, true, &[], &[])
            .is_err()
    );
    Ok(())
}

#[test]
fn selection_validation_precedes_network_and_cache_access() -> Result<()> {
    let tmp = tempdir()?;
    let tools = Tools::in_directory(tmp.path(), true)?;
    for entries in [
        json!("guava"),
        json!([]),
        json!([1]),
        json!(["guava", "guava"]),
        json!(["guava", "unknown"]),
        json!(["guava:31.0-jre"]),
        json!(["https://example.invalid/unpinned.jar"]),
    ] {
        let options = json!({"java-provided": entries});
        assert!(
            tools
                .java_provided(&options, true, false, &[], &[])
                .is_err()
        );
    }
    let options = json!({"java-provided": ["guava"]});
    assert!(
        tools
            .java_provided(&options, false, false, &[], &[])
            .is_err()
    );
    assert!(!tools.root.join("downloads").exists());
    Ok(())
}

#[test]
fn minecraft_provided_pins_cover_runtime_dependencies_and_use_no_base_slot() -> Result<()> {
    let tmp = tempdir()?;
    let tools = Tools::in_directory(tmp.path(), true)?;
    let options = json!({"java-provided": ["authlib", "gson", "guava", "log4j-api"]});
    let selected = tools.manifest.select_provided(&options, true)?;
    let names: Vec<_> = selected
        .iter()
        .map(|d| d.0.rsplit('/').next().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "authlib-13.0.85.jar",
            "gson-2.15.0.jar",
            "guava-33.8.0-jre.jar",
            "failureaccess-1.0.3.jar",
            "log4j-api-2.26.0.jar"
        ]
    );
    assert!(
        selected
            .iter()
            .all(|pin| !tools.manifest.classpath.iter().any(|d| d.1 == pin.1))
    );
    assert!(
        tools
            .manifest
            .classpath
            .iter()
            .any(|d| d.0.contains("/jspecify/"))
    );
    Ok(())
}

#[test]
fn guava_future_annotations_are_a_separate_compile_only_group() -> Result<()> {
    let tmp = tempdir()?;
    let tools = Tools::in_directory(tmp.path(), true)?;
    let settings = json!({"java-provided": ["guava", "guava-annotations"]});
    let selected = tools.manifest.select_provided(&settings, true)?;
    assert_eq!(selected.len(), 3);
    let annotation = selected[2];
    assert!(annotation.0.ends_with("/j2objc-annotations-3.1.jar"));
    assert!(!tools.manifest.classpath.iter().any(|d| d.1 == annotation.1));
    let settings = json!({"java-provided": ["guava-annotations"]});
    let missing = tools.java_provided(&settings, true, false, &[], &[]);
    let error = missing.err().context("unexpected offline cache hit")?;
    assert!(error.to_string().contains(&annotation.0), "{error:#}");
    Ok(())
}

fn jar(class: &str) -> Result<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(format!("{class}.class"), SimpleFileOptions::default())?;
    Ok(zip.finish()?.into_inner())
}

#[test]
fn cache_integrity_and_shadowing_cover_direct_and_nested_classes() -> Result<()> {
    let tmp = tempdir()?;
    let mut tools = Tools::in_directory(tmp.path(), true)?;
    let payload = jar("sample/External")?;
    let sha = digest(&payload);
    let dir = tools.root.join("downloads").join(&sha);
    fs::create_dir_all(&dir)?;
    let path = dir.join("fixture.jar");
    fs::write(&path, &payload)?;
    tools.manifest.provided.insert(
        "sample".into(),
        vec![Download(
            "https://libraries.minecraft.net/example/fixture.jar".into(),
            sha.clone(),
        )],
    );
    let options = json!({"java-provided":["sample"]});
    let selected = tools.java_provided(&options, true, false, &[], &[])?;
    assert_eq!(selected.paths.as_slice(), std::slice::from_ref(&path));
    assert_eq!(tools.classpath_pin(&path), Some(sha.as_str()));
    for name in [
        "sample/External.class",
        "META-INF/versions/25/sample/External.class",
    ] {
        assert!(selected.check_output([name.to_string()].iter()).is_err());
    }
    selected.check_output(["sample/Consumer.class".to_string()].iter())?;
    let nested = tmp.path().join("module.jar");
    fs::write(&nested, &payload)?;
    assert!(
        tools
            .java_provided(&options, true, false, &[], &[nested])
            .is_err()
    );
    fs::write(&path, jar("sample/Altered")?)?;
    assert!(
        tools
            .java_provided(&options, true, false, &[], &[])
            .is_err()
    );
    Ok(())
}

#[test]
fn external_lock_cannot_override_the_game_version() -> Result<()> {
    let tmp = tempdir()?;
    let tools = Tools::in_directory(tmp.path(), true)?;
    let path = tmp.path().join("lock.json");
    let name = "com.google.guava:guava:32.0.1-jre";
    let lock = json!({
        "schema":1,"minecraft":versions()["minecraft"],"groups":{"example":[name]},
        "artifacts":[{"coordinate":name,"repository":"central","license":"Apache-2.0","sha256":"0".repeat(64)}]
    });
    fs::write(&path, serde_json::to_vec(&lock)?)?;
    assert!(tools.locked_classpath(&path, "example").is_err());
    assert!(!tools.root.join("downloads").exists());
    Ok(())
}

fn check_packaged_jar(path: &Path) -> Result<()> {
    let mut zip = ZipArchive::new(fs::File::open(path)?)?;
    assert!(zip.by_name("app/Consumer.class").is_ok());
    for name in zip.file_names() {
        let name = name?;
        assert!(
            !name.starts_with("com/google/")
                && !name.starts_with("com/mojang/authlib/")
                && !name.ends_with(".jar"),
            "{name}"
        );
    }
    Ok(())
}

fn resolve_doctor_lock(tools: &Tools, root: &Path) -> Result<Vec<PathBuf>> {
    let guava = "com.google.guava:guava:33.8.0-jre";
    let failure = "com.google.guava:failureaccess:1.0.3";
    let lock = json!({
        "schema":1, "minecraft":versions()["minecraft"],
        "groups":{"example":[guava]},
        "artifacts":[
            {"coordinate":guava, "repository":"managed", "license":"Apache-2.0", "requires":[failure]},
            {"coordinate":failure, "repository":"managed", "license":"Apache-2.0"}
        ]
    });
    let path = root.join("development.json");
    fs::write(&path, serde_json::to_vec(&lock)?)?;
    tools.locked_classpath(&path, "example")
}

#[test]
#[ignore = "requires the managed JDK and a native mod build"]
fn checked_provided() -> Result<()> {
    use crate::{bridge, native::Project, tools};

    let tools = Tools::new(false)?;
    let mut project = Project::find(Some("adapters-fixture"), None)?;
    let library = project.build(&tools, &tools::platform(), true, false)?;
    let tmp = tempfile::tempdir_in(&project.target)?;
    let root = tmp.path();
    project.target = root.join("out");
    project.package.manifest_path = root.join("Cargo.toml").try_into()?;
    let libraries = std::slice::from_ref(&library);
    // A doctor --classpath resolution shares the managed cache only.
    let classpath = resolve_doctor_lock(&tools, root)?;
    assert_eq!(classpath.len(), 2);
    fs::create_dir(root.join("bridge"))?;
    fs::write(
        root.join("bridge/Consumer.java"),
        "package app; public final class Consumer {}",
    )?;
    project.package.metadata = json!({"fabric":{"java-sources":"bridge"}});
    let jar = bridge::package(&tools, &project, libraries, "-without")?;
    check_packaged_jar(&jar)?;

    // A raw runtime dependency cannot be used as a nested Fabric module.
    let module = root.join("library.jar");
    fs::copy(&classpath[0], &module)?;
    let settings = &mut project.package.metadata["fabric"];
    settings["nested-jars"] = json!({"library.jar":tools::file_hash(&module)?});
    let error = bridge::package(&tools, &project, libraries, "-raw").unwrap_err();
    assert!(
        error.to_string().contains("not a Fabric module"),
        "{error:#}"
    );

    // Reject a module that tries to define an already-provided Java class.
    let mut zip = ZipWriter::new(fs::File::create(&module)?);
    zip.start_file("fabric.mod.json", SimpleFileOptions::default())?;
    zip.write_all(br#"{"schemaVersion":1,"id":"shadow","version":"1"}"#)?;
    zip.start_file(
        "com/google/common/collect/Multimap.class",
        SimpleFileOptions::default(),
    )?;
    drop(zip.finish()?);
    project.package.metadata["fabric"]["java-provided"] = json!(["guava"]);
    project.package.metadata["fabric"]["nested-jars"] =
        json!({"library.jar":tools::file_hash(&module)?});
    let error = bridge::package(&tools, &project, libraries, "-shadow").unwrap_err();
    assert!(
        error
            .to_string()
            .contains("duplicate class com/google/common/collect/Multimap"),
        "{error:#}"
    );

    // Request Authlib independently. A type reference must compile against
    // the provided JAR without adding that JAR or its classes to the mod.
    project.package.metadata =
        json!({"fabric":{"java-sources":"bridge","java-provided":["authlib"]}});
    fs::write(
        root.join("bridge/Consumer.java"),
        "package app; public final class Consumer { public com.mojang.authlib.GameProfile profile; }",
    )?;
    for tool in [&tools, &Tools::in_directory(&tools.root, true)?] {
        let jar = bridge::package(tool, &project, libraries, "-authlib")?;
        bridge::verify(tool, &project, &jar)?;
        check_packaged_jar(&jar)?;
    }

    project.package.metadata["fabric"]["java-provided"] =
        json!(["guava", "authlib", "guava-annotations"]);
    fs::write(
        root.join("bridge/Consumer.java"),
        r#"package app;
        public final class Consumer {
            public com.mojang.authlib.GameProfile profile;
            public com.google.common.collect.Multimap<String, String> entries;
            public com.google.common.util.concurrent.internal.InternalFutureFailureAccess failure;
            public static final class Job extends com.google.common.util.concurrent.AbstractFuture<String> {}
        }
    "#,
    )?;
    for tool in [&tools, &Tools::in_directory(&tools.root, true)?] {
        let jar = bridge::package(tool, &project, libraries, "-provided")?;
        bridge::verify(tool, &project, &jar)?;
        check_packaged_jar(&jar)?;
    }
    Ok(())
}
