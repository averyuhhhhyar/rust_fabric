//! Integration checks use the same managed compiler, JAR and JVM as packaging.
use crate::{
    bridge,
    native::Project,
    tools::{self, Tools},
};
use anyhow::{Result, ensure};
use std::{env, path::Path};

mod event_filters;

fn include_sources(dir: &Path, cmd: &mut std::process::Command) -> Result<()> {
    for entry in dir.read_dir()? {
        let path = entry?.path();
        if path.is_dir() {
            include_sources(&path, cmd)?;
        } else if path.extension().is_some_and(|ext| ext == "java") {
            cmd.arg(path);
        }
    }
    Ok(())
}

fn harness(measure: bool) -> Result<()> {
    let tools = Tools::new(false)?;
    let project = Project::find(Some("interop-fixture"), None)?;
    let library = project.build(&tools, &tools::platform(), true, false)?;
    let jar = bridge::package(&tools, &project, &[library], "-test")?;
    let tmp = tempfile::tempdir_in(&project.target)?;
    let sources = project.root.join("tests/fixtures/interop/java");
    let mut classpath = tools.classpath()?;
    classpath.insert(0, jar);
    let mut javac = tools.java("javac")?;
    javac
        .args(["-proc:none", "-Xlint:all,-classfile", "-Werror", "-d"])
        .arg(tmp.path())
        .arg("-classpath")
        .arg(env::join_paths(&classpath)?)
        .arg("-sourcepath")
        .arg(&sources);
    include_sources(&sources, &mut javac)?;
    tools::run(&mut javac)?;
    classpath.insert(0, tmp.path().to_owned());
    let cp = env::join_paths(classpath)?;
    for &(count, mode) in if measure {
        &[
            ("1", "bench"),
            ("10", "bench"),
            ("100", "bench"),
            ("1000", "bench"),
            ("1", "ordinary"),
            ("10", "ordinary"),
            ("1000", "ordinary"),
            ("1", "read"),
            ("10", "read"),
            ("8", "heavy-local"),
            ("8", "heavy"),
        ][..]
    } else {
        &[("1000", "check"), ("1", "tasks"), ("1000", "tasks")][..]
    } {
        let mut java = tools.java("java")?;
        java.env_remove("RUST_FABRIC_PROBE");
        if measure && mode != "bench" {
            java.env("RUST_FABRIC_PROBE", mode);
        }
        if !measure {
            java.args(["-Xcheck:jni", "-XX:MaxJNILocalCapacity=512"]);
        }
        let output = java
            .arg("--enable-native-access=ALL-UNNAMED")
            .arg(format!("-Drustfabric.cache={}", tmp.path().display()))
            .arg("-cp")
            .arg(&cp)
            .arg("dev.rustfabric.interop.Harness")
            .args([count, mode])
            .output()?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        ensure!(
            output.status.success(),
            "JVM probe failed:\n{stdout}\n{stderr}"
        );
        for log in [&stdout, &stderr] {
            ensure!(
                !log.contains("WARNING in native method") && !log.contains("WARNING: JNI"),
                "{log}"
            );
        }
        print!("{stdout}");
    }
    Ok(())
}

#[test]
#[ignore = "provisions the managed JDK and builds a release cdylib"]
fn checked_jni() -> Result<()> {
    harness(false)
}

#[test]
#[ignore = "local microbenchmarks, run with --nocapture"]
fn measure_jvm() -> Result<()> {
    harness(true)
}

#[test]
#[ignore = "builds a real hook library and races exports under checked JNI"]
fn checked_hooks() -> Result<()> {
    let tools = Tools::new(false)?;
    let mut project = Project::find(Some("hooks-fixture"), None)?;
    // Include the lookup probe only in this test JAR, in the same javac run.
    project.package.metadata["fabric"]["java-sources"] = "probe".into();
    let lib = project.build(&tools, &tools::platform(), true, false)?;
    let jar = bridge::package(&tools, &project, std::slice::from_ref(&lib), "-checked")?;
    bridge::check_hook_archive(&project, &jar, &lib.metadata)?;
    let source = std::fs::read_to_string(jar.with_extension("java"))?;
    ensure!(
        !source.contains("NotLinked"),
        "dead reflection survived selection"
    );
    check_report(&jar)?;
    for (file, expected) in [
        ("Checked.java", "4096 concurrent"),
        ("Segments.java", "8192 concurrent confined"),
    ] {
        let result = tools
            .java("java")?
            .args([
                "--enable-native-access=ALL-UNNAMED",
                "-Xcheck:jni",
                "-XX:MaxJNILocalCapacity=512",
                "-cp",
            ])
            .arg(&jar)
            .arg(project.root.join("tests/fixtures/hooks").join(file))
            .output()?;
        let out = String::from_utf8_lossy(&result.stdout);
        let err = String::from_utf8_lossy(&result.stderr);
        ensure!(
            result.status.success()
                && out.contains(expected)
                && !out.contains("WARNING")
                && !err.contains("WARNING"),
            "checked hooks in {file} failed: {out} {err}"
        );
        println!("{out}");
    }
    Ok(())
}

fn check_report(jar: &std::path::Path) -> Result<()> {
    use anyhow::Context;
    use serde_json::{Value, json};
    use std::{collections::BTreeSet, fs, io::Read};

    let doc: Value = serde_json::from_slice(&fs::read(jar.with_extension("bindings.json"))?)?;
    let mut archive = zip::ZipArchive::new(fs::File::open(jar)?)?;
    let mut entries = BTreeSet::new();
    for name in archive.file_names() {
        let name = name?;
        if let Some(owner) = name.strip_suffix(".class") {
            entries.insert(owner.replace('/', "."));
        }
    }
    ensure!(
        doc["generated_classes"] == json!(entries),
        "incorrect generated class list"
    );
    ensure!(
        doc["sources"]["sha256"] == tools::file_hash(&jar.with_extension("sources.zip"))?,
        "incorrect source checksum"
    );
    let mut segment = false;
    for hook in doc["hooks"].as_array().context("missing hooks")? {
        let jvm = &hook["jvm"];
        let owner = jvm["owner"].as_str().context("missing JVM owner")?;
        let file = format!("{}.class", owner.replace('.', "/"));
        let mut bytes = Vec::new();
        archive.by_name(&file)?.read_to_end(&mut bytes)?;
        let class = cafebabe::parse_class_with_options(
            &bytes,
            cafebabe::ParseOptions::default().parse_bytecode(false),
        )?;
        let has_method = |name: &Value, signature: &Value| {
            class.methods.iter().any(|m| {
                name.as_str() == Some(&*m.name)
                    && signature.as_str() == Some(m.descriptor.to_string().as_str())
            })
        };
        ensure!(
            has_method(&jvm["method"], &jvm["descriptor"]),
            "missing {jvm} in {file}"
        );
        if hook["segments"].is_object() {
            ensure!(has_method(
                &hook["segments"]["name"],
                &hook["segments"]["signature"]
            ));
            segment |= owner == "dev.example.Mesh" && jvm["method"] == "copy";
        }
    }
    ensure!(segment, "dual overload not reported");
    Ok(())
}

#[test]
#[ignore = "builds a JNI adapter, checks exception handling and races class-local method caches"]
fn checked_adapters() -> Result<()> {
    let tools = Tools::new(false)?;
    let project = Project::find(Some("adapters-fixture"), None)?;
    for release in [false, true] {
        let lib = project.build(&tools, &tools::platform(), release, false)?;
        let suffix = if release { "-checked" } else { "-dev-checked" };
        let jar = bridge::package(&tools, &project, &[lib], suffix)?;
        run_adapter_jar(&tools, &project, &jar)?;
    }
    Ok(())
}

fn run_adapter_jar(tools: &Tools, project: &Project, jar: &std::path::Path) -> Result<()> {
    let tmp = tempfile::tempdir_in(&project.target)?;
    let result = tools
        .java("java")?
        .arg(format!("-Drustfabric.cache={}", tmp.path().display()))
        .args([
            "--enable-native-access=ALL-UNNAMED",
            "-Xcheck:jni",
            "-Xverify:all",
            "-XX:MaxJNILocalCapacity=512",
            "-jar",
        ])
        .arg(jar)
        .output()?;
    let out = String::from_utf8_lossy(&result.stdout);
    let err = String::from_utf8_lossy(&result.stderr);
    ensure!(
        result.status.success()
            && out.contains("8192 concurrent")
            && !out.contains("WARNING")
            && !err.contains("WARNING"),
        "checked adapters failed: {out} {err}"
    );
    println!("{out}");
    Ok(())
}
