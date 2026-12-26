use super::*;
use crate::{Cli, tools::digest};
use clap::Parser;
use serde_json::{Value, json};
use std::{
    fs,
    io::{Cursor, Write},
};
use tempfile::tempdir;
use zip::{ZipWriter, write::SimpleFileOptions};

fn jar(classes: &[&str], manifest: &str) -> Vec<u8> {
    let mut jar = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    jar.start_file("META-INF/MANIFEST.MF", options).unwrap();
    jar.write_all(manifest.as_bytes()).unwrap();
    for name in classes {
        jar.start_file(format!("{name}.class"), options).unwrap();
    }
    jar.finish().unwrap().into_inner()
}

fn manifest() -> Manifest {
    serde_json::from_str(include_str!("../../../../../versions/26.4.1-tools.json")).unwrap()
}

fn lock(dependencies: &[(&str, &[&str])]) -> Value {
    let artifacts: Vec<_> = dependencies
        .iter()
        .map(|(dep, edges)| {
            json!({
                "coordinate":dep,
                "requires": edges,
                "license":"Apache-2.0",
                "repository":"central",
                "sha256": "a".repeat(64)
            })
        })
        .collect();
    json!({"schema":1,"minecraft":versions()["minecraft"],"groups":{"test":[dependencies[0].0]},"artifacts":artifacts})
}

#[test]
fn doctor_requires_a_group_and_lock_together() {
    let parse = |args: &[&str]| {
        Cli::try_parse_from(["fabric", "doctor"].into_iter().chain(args.iter().copied()))
    };
    assert!(parse(&["--classpath", "lock.json"]).is_err());
    assert!(parse(&["--group", "maps"]).is_err());
    assert!(
        parse(&[
            "--group",
            "maps",
            "--classpath",
            "lock.json",
            "--print",
            "java-home"
        ])
        .is_err()
    );
    assert!(parse(&["--group", "maps", "--classpath", "lock.json"]).is_ok());
}

#[test]
fn selected_graph_preserves_dependency_order_and_shares_diamonds() -> Result<()> {
    let entries = [
        ("g:a:1", &["g:b:1", "g:c:2"][..]),
        ("g:b:1", &["g:d:1.1:api"]),
        ("g:c:2", &["g:d:1.1:api"]),
        ("g:d:1.1:api", &[]),
        ("unused:unrelated:9", &[]),
    ];
    let lock: Lock = serde_json::from_value(lock(&entries))?;
    let selected = lock.resolve(&manifest(), "test")?;
    let keys: Vec<_> = selected.iter().map(|(key, _)| *key).collect();
    assert_eq!(keys, ["g:a:1", "g:b:1", "g:d:1.1:api", "g:c:2"]);
    assert!(selected[2].1.0.ends_with("/g/d/1.1/d-1.1-api.jar"));
    assert!(lock.resolve(&manifest(), "unknown").is_err());
    Ok(())
}

#[test]
fn conflicts_and_incomplete_graphs_fail_before_a_network_access() -> Result<()> {
    for graph in [
        lock(&[("g:a:1", &["g:b:2"]), ("g:b:2", &["g:a:1"])]),
        lock(&[
            ("g:a:1", &["g:b:1", "g:b:2"]),
            ("g:b:1", &[]),
            ("g:b:2", &[]),
        ]),
        lock(&[("g:a:1", &["missing:jar:1"])]),
        lock(&[("g:a:1", &[]), ("g:a:1", &[])]),
        lock(&[("org.joml:joml:1.0", &[])]),
        lock(&[("org.joml:joml:1.10.9", &[])]),
    ] {
        let lock: Lock = serde_json::from_value(graph)?;
        assert!(lock.resolve(&manifest(), "test").is_err());
    }
    Ok(())
}

#[test]
fn managed_pins_share_the_existing_cache() -> Result<()> {
    let mut spec = lock(&[("org.joml:joml:1.10.9", &[])]);
    spec["artifacts"][0]["repository"] = json!("managed");
    spec["artifacts"][0]["sha256"] = Value::Null;
    let lock: Lock = serde_json::from_value(spec)?;
    let manifest = manifest();
    let selected = lock.resolve(&manifest, "test")?;
    assert!(manifest.vulkan.iter().any(|d| d.1 == selected[0].1.1));
    Ok(())
}

#[test]
fn platform_bundles_select_one_matching_minecraft_classifier() -> Result<()> {
    let lock: Lock = serde_json::from_str(include_str!(
        "../../../../../benchmarks/java/dependencies.json"
    ))?;
    for (target, classifier) in [
        ("linux-x86_64", "linux"),
        ("windows-x86_64", "windows"),
        ("macos-x86_64", "macos"),
        ("macos-aarch64", "macos-arm64"),
    ] {
        let classpath = lock.resolve(&manifest(), &format!("lwjgl-{target}"))?;
        assert_eq!(classpath.len(), 2);
        let native = &classpath[0].1.0;
        assert!(native.starts_with(MINECRAFT));
        assert!(native.ends_with(&format!("-natives-{classifier}.jar")));
        assert!(!classpath[1].1.0.contains("-natives-"));
    }
    Ok(())
}

#[test]
fn incompatible_tool_dependencies_never_share_a_jvm() -> Result<()> {
    let mut lock: Lock = serde_json::from_str(include_str!(
        "../../../../../benchmarks/java/dependencies.json"
    ))?;
    let mut roots = lock.groups["jmh"].clone();
    roots.extend_from_slice(&lock.groups["jcstress"]);
    lock.groups.insert("both".into(), roots);
    // jcstress needs the Collection-returning OptionDescriptor.options().
    // JMH uses a newer, binary-incompatible jopt-simple release.
    let Err(error) = lock.resolve(&manifest(), "both") else {
        panic!("combined classpath accepted incompatible jopt-simple versions");
    };
    assert!(error.to_string().contains("net.sf.jopt-simple"));
    Ok(())
}

#[test]
fn paths_and_digests_must_be_literal() -> Result<()> {
    for input in [
        "../g:a:1",
        "a:b:1:../../x",
        "a:b:1-SNAPSHOT",
        "a:b:1.+",
        "b:a:latest",
        "g:a:1:x:y",
        "a:b:1\r\n",
        "a:b:1:",
    ] {
        assert!(Coordinate::parse(input).is_err(), "{input}");
    }
    for (key, value) in [("sha256", "../not-a-hash"), ("license", " ")] {
        let mut spec = lock(&[("g:a:1", &[])]);
        spec["artifacts"][0][key] = json!(value);
        let lock: Lock = serde_json::from_value(spec)?;
        assert!(lock.resolve(&manifest(), "test").is_err());
    }
    Ok(())
}

#[test]
fn class_collisions_include_runtime_multi_release_overrides() -> Result<()> {
    let dir = tempdir()?;
    let path = dir.path().join("module.jar");
    let mut owners = BTreeMap::new();
    fs::write(
        &path,
        jar(
            &[
                "a/A",
                "META-INF/versions/22/a/A",
                "META-INF/versions/26/a/B",
                "module-info",
            ],
            "Multi-Release: true\r\n",
        ),
    )?;
    check_classes(&path, "one", &mut owners, 25)?;
    fs::write(&path, jar(&["a/B", "module-info"], ""))?;
    check_classes(&path, "two", &mut owners, 25)?;
    fs::write(
        &path,
        jar(&["META-INF/versions/25/a/A"], "Multi-Release: true\r\n"),
    )?;
    assert!(check_classes(&path, "three", &mut owners, 25).is_err());
    fs::write(
        &path,
        jar(&[], "Manifest-Version: 1.0\r\nclass-PATH: extra.jar\r\n"),
    )?;
    assert!(check_classes(&path, "four", &mut owners, 25).is_err());
    Ok(())
}

#[test]
fn only_visible_overlays_shadow_other_artifacts() -> Result<()> {
    let dir = tempdir()?;
    let path = dir.path().join("module.jar");
    let mut owners = BTreeMap::from([("a/A".to_owned(), "owner")]);
    for manifest in [
        "",
        "Multi-Release: false\r\n",
        "Multi-Release: tr\r\n ue\r\n",
        "Manifest-Version: 1.0\r\n\r\nName: a/A.class\r\nMulti-Release: true\r\n",
    ] {
        fs::write(&path, jar(&["META-INF/versions/9/a/A"], manifest))?;
        check_classes(&path, "inactive", &mut owners, 25)?;
    }
    let flag = "Manifest-Version: 1.0\r\nmULTI-Release: TrUE\r\n";
    for version in ["7", "09", "+9", "26"] {
        let entry = format!("META-INF/versions/{version}/a/A");
        fs::write(&path, jar(&[&entry], flag))?;
        check_classes(&path, "inert", &mut owners, 25)?;
    }
    for version in ["8", "9", "25"] {
        let entry = format!("META-INF/versions/{version}/a/A");
        fs::write(&path, jar(&[&entry], flag))?;
        let mut known = owners.clone();
        assert!(check_classes(&path, "active", &mut known, 25).is_err());
    }
    Ok(())
}

#[test]
fn offline_requires_the_original_jar_digest() -> Result<()> {
    let dir = tempdir()?;
    let tools = Tools {
        root: dir.path().to_owned(),
        manifest: manifest(),
        offline: true,
    };
    let path = dir.path().join("lock.json");
    let mut config = lock(&[("g:a:1", &[]), ("g:b:2", &[])]);
    let jar = jar(&["a/A"], "");
    let hash = digest(&jar);
    config["artifacts"][0]["sha256"] = json!(hash);
    fs::write(&path, config.to_string())?;
    assert!(tools.locked_classpath(&path, "test").is_err());
    let cached = dir.path().join("downloads").join(&hash).join("a-1.jar");
    fs::write(&cached, &jar)?;
    assert_eq!(
        tools.locked_classpath(&path, "test")?,
        std::slice::from_ref(&cached)
    );
    fs::write(&cached, b"corrupt")?;
    assert!(tools.locked_classpath(&path, "test").is_err());
    assert!(!dir.path().join("downloads").join("a".repeat(64)).exists());
    Ok(())
}

#[test]
fn development_lock_reaches_every_pin_and_resolves_without_network() -> Result<()> {
    let lock: Lock = serde_json::from_str(include_str!(
        "../../../../../benchmarks/java/dependencies.json"
    ))?;
    let mut seen = BTreeSet::new();
    let manifest = manifest();
    for group in lock.groups.keys() {
        for (coordinate, _) in lock.resolve(&manifest, group)? {
            seen.insert(coordinate);
        }
    }
    assert_eq!(seen.len(), lock.artifacts.len());
    Ok(())
}
