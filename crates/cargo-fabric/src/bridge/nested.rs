//! Carry already-built Fabric modules through packaging without unpacking
//! their classes into the parent or recompiling their mixins.
use crate::tools::digest;
use anyhow::{Context, Result, ensure};
use cargo_metadata::Package;
use serde_json::{Value, json};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
};
use zip::ZipArchive;

#[derive(Debug)]
pub(super) struct Module<'a> {
    path: &'a str,
    hash: &'a str,
    entry: String,
}

fn modules(settings: &Value) -> Result<Vec<Module<'_>>> {
    let Some(value) = settings.get("nested-jars") else {
        return Ok(Vec::new());
    };
    let mut files = BTreeSet::new();
    let mut selected = Vec::new();
    for (path, hash) in value
        .as_object()
        .context("nested-jars must map local JAR paths to SHA-256 digests")?
    {
        ensure!(
            path.split('/').all(|part| !matches!(part, "" | "." | "..")
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b".+_-".contains(&b))),
            "expected a crate-relative nested JAR path, got {path}"
        );
        let name = path.rsplit('/').next().context("missing JAR name")?;
        ensure!(
            name.len() > 4 && name.ends_with(".jar"),
            "invalid nested JAR name {name}"
        );
        ensure!(
            files.insert(name.to_ascii_lowercase()),
            "duplicate nested JAR name {name}"
        );
        let hash = hash
            .as_str()
            .context("nested JAR digest must be a string")?;
        ensure!(
            hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()),
            "invalid SHA-256 for {name}"
        );
        selected.push(Module {
            path,
            hash,
            entry: format!("META-INF/jars/{name}"),
        });
    }
    selected.sort_by(|a, b| a.entry.cmp(&b.entry));
    Ok(selected)
}

pub(super) fn metadata(settings: &Value, doc: &mut Value) -> Result<()> {
    if let Some(api) = settings.get("fabric-api") {
        match api.as_str() {
            Some("aggregate") => {}
            Some("modules") => {
                doc["depends"]
                    .as_object_mut()
                    .context("missing dependencies")?
                    .remove("fabric-api");
            }
            _ => anyhow::bail!("metadata.fabric.fabric-api must be \"aggregate\" or \"modules\""),
        }
    }
    let modules = modules(settings)?;
    if !modules.is_empty() {
        doc["jars"] = Value::Array(
            modules
                .iter()
                .map(|item| json!({"file":item.entry}))
                .collect(),
        );
    }
    Ok(())
}

impl Module<'_> {
    fn read(&self, root: &Path) -> Result<Vec<u8>> {
        let mut source = root.to_owned();
        for component in self.path.split('/') {
            source.push(component);
            ensure!(
                !source.is_symlink(),
                "symlink in nested JAR path {}",
                self.path
            );
        }
        ensure!(source.is_file(), "missing nested JAR {}", self.path);
        fs::read(source).with_context(|| format!("reading {}", self.path))
    }

    fn check(&self, bytes: &[u8], ids: &mut BTreeSet<String>) -> Result<()> {
        ensure!(
            digest(bytes).eq_ignore_ascii_case(self.hash),
            "SHA-256 mismatch for {}",
            self.path
        );
        let mut zip = ZipArchive::new(Cursor::new(bytes))?;
        let file = zip
            .by_name("fabric.mod.json")
            .with_context(|| format!("{} is not a Fabric module", self.path))?;
        ensure!(file.size() <= 1 << 20, "oversize nested fabric.mod.json");
        let info: Value = serde_json::from_reader(file.take((1 << 20) + 1))?;
        let id = info["id"]
            .as_str()
            .context("missing nested Fabric module id")?;
        ensure!(
            !id.is_empty() && info["version"].as_str().is_some_and(|s| !s.is_empty()),
            "missing nested module id or version"
        );
        ensure!(ids.insert(id.to_owned()), "duplicate Fabric mod id {id}");
        Ok(())
    }
}

/// Use the exact verified bytes on the javac class path and in the JAR.
/// Neither step reopens the original after verification.
pub(super) fn package(
    package: &Package,
    id: &str,
    tmp: &Path,
    files: &mut BTreeMap<String, Cow<'_, [u8]>>,
) -> Result<Vec<PathBuf>> {
    let mut ids = BTreeSet::from([id.to_owned()]);
    let mut classpath = Vec::new();
    let root = package
        .manifest_path
        .parent()
        .context("missing crate root")?
        .as_std_path();
    for module in modules(&package.metadata["fabric"])? {
        let bytes = module.read(root)?;
        module.check(&bytes, &mut ids)?;
        let path = tmp.join(&module.entry);
        fs::create_dir_all(path.parent().context("missing nested JAR directory")?)?;
        fs::write(&path, &bytes)?;
        classpath.push(path);
        files.insert(module.entry, Cow::Owned(bytes));
    }
    Ok(classpath)
}

pub(super) fn inspect(
    package: &Package,
    id: &str,
    archive: &mut ZipArchive<fs::File>,
) -> Result<()> {
    let mut ids = BTreeSet::from([id.to_owned()]);
    for module in modules(&package.metadata["fabric"])? {
        let mut bytes = Vec::new();
        archive.by_name(&module.entry)?.read_to_end(&mut bytes)?;
        module.check(&bytes, &mut ids)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::{ZipWriter, write::SimpleFileOptions};

    fn fixture() -> Result<Vec<u8>> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file("fabric.mod.json", SimpleFileOptions::default())?;
        zip.write_all(br#"{"schemaVersion":1,"id":"fixture","version":"1.1.0"}"#)?;
        Ok(zip.finish()?.into_inner())
    }

    #[test]
    fn pinned_nested_modules_preserve_identity() -> Result<()> {
        let bytes = fixture()?;
        let settings =
            json!({"fabric-api":"modules","nested-jars":{"vendor/module.jar":digest(&bytes)}});
        let mut doc =
            json!({"depends":{"minecraft":"26.4.1","fabric-api":"*","fabricloader":">=0.20.1"}});
        metadata(&settings, &mut doc)?;
        assert!(doc["depends"].get("fabric-api").is_none());
        assert_eq!(doc["depends"]["minecraft"], "26.4.1");
        assert_eq!(doc["jars"], json!([{"file":"META-INF/jars/module.jar"}]));
        let jars = modules(&settings)?;
        let mut ids = BTreeSet::new();
        jars[0].check(&bytes, &mut ids)?;
        assert!(jars[0].check(&bytes, &mut ids).is_err());
        assert!(jars[0].check(b"wrong", &mut BTreeSet::new()).is_err());
        Ok(())
    }

    #[test]
    fn paths_and_names_are_unambiguous() {
        for path in [
            "..",
            "a.txt",
            "../a.jar",
            "lib//a.jar",
            "/a.jar",
            "./a.jar",
            r"C:\a.jar",
            "a/../b.jar",
        ] {
            assert!(
                modules(&json!({"nested-jars":{(path):"a".repeat(64)}})).is_err(),
                "{path}"
            );
        }
        assert!(
            modules(&json!({"nested-jars":{"x/A.jar":"a".repeat(64),"b/a.jar":"b".repeat(64)}}))
                .is_err()
        );
        assert!(metadata(&json!({"fabric-api":"module"}), &mut json!({})).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn nested_paths_do_not_follow_symlinks() -> Result<()> {
        use std::os::unix::fs::symlink;
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let bytes = fixture()?;
        fs::create_dir(root.join("real"))?;
        fs::write(root.join("real/lib.jar"), &bytes)?;
        symlink(root.join("real"), root.join("indirect"))?;
        symlink(root.join("real/lib.jar"), root.join("alias.jar"))?;
        for path in ["indirect/lib.jar", "alias.jar"] {
            let settings = json!({"nested-jars":{(path):digest(&bytes)}});
            let err = modules(&settings)?[0].read(root).unwrap_err();
            assert!(err.to_string().contains("symlink"));
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires the managed JDK and a native mod build"]
    fn checked_nested() -> Result<()> {
        use crate::{
            bridge,
            native::Project,
            tools::{self, Tools},
        };

        let tools = Tools::new(false)?;
        let mut project = Project::find(Some("adapters-fixture"), None)?;
        let lib = project.build(&tools, &tools::platform(), true, false)?;
        let tmp = tempfile::tempdir_in(&project.target)?;
        let root = tmp.path();
        project.target = root.join("out");
        project.package.manifest_path = root.join("Cargo.toml").try_into()?;

        // javac must see the verified dependency, but the outer JAR must
        // contain the original nested JAR, without flattening its classes.
        let dependency = root.join("Dependency.java");
        fs::write(&dependency, "package dep; public final class Dependency {}")?;
        tools::run(tools.java("javac")?.arg("-d").arg(root).arg(dependency))?;
        let module = root.join("dep.jar");
        let mut zip = ZipWriter::new(fs::File::create(&module)?);
        for (name, data) in [
            (
                "dep/Dependency.class",
                fs::read(root.join("dep/Dependency.class"))?,
            ),
            (
                "fabric.mod.json",
                br#"{"schemaVersion":1,"id":"dep","version":"1"}"#.to_vec(),
            ),
        ] {
            zip.start_file(name, SimpleFileOptions::default())?;
            zip.write_all(&data)?;
        }
        drop(zip.finish()?);
        let bytes = fs::read(&module)?;
        // Supply one precompiled class in addition to the pinned nested
        // module. Changing an inlined constant has to recompile Consumer.
        let compiled = root.join("adapters");
        let supplied = root.join("Supplied.java");
        let change = |version: i32| -> Result<()> {
            fs::write(
                &supplied,
                format!(
                    "package app; public class Supplied {{ public static final int VALUE = {version}; }}"
                ),
            )?;
            tools::run(tools.java("javac")?.arg("-d").arg(&compiled).arg(&supplied))
        };
        change(1)?;
        project.package.metadata = json!({"fabric":{
            "java-sources":"bridge", "java-classes":"adapters", "fabric-api":"modules",
            "nested-jars":{"dep.jar":digest(&bytes)}
        }});
        fs::create_dir(root.join("bridge"))?;
        fs::write(
            root.join("bridge/Consumer.java"),
            "package app; public final class Consumer { public dep.Dependency value; public static final int V = Supplied.VALUE; }",
        )?;
        let jar = bridge::package(&tools, &project, std::slice::from_ref(&lib), "-nested")?;
        bridge::inspect(&project, &jar)?;
        let receipt = || -> Result<Value> {
            Ok(serde_json::from_slice(&fs::read(
                jar.with_extension("bindings.json"),
            )?)?)
        };
        let consumer = || -> Result<Vec<u8>> {
            let mut data = Vec::new();
            ZipArchive::new(fs::File::open(&jar)?)?
                .by_name("app/Consumer.class")?
                .read_to_end(&mut data)?;
            Ok(data)
        };
        let first = receipt()?;
        let initial = consumer()?;
        let generated = first["generated_classes"].as_array().unwrap();
        assert!(generated.contains(&json!("app.Consumer")));
        assert!(!generated.contains(&json!("app.Supplied")));
        if bridge::javac::clean_environment() {
            assert!(first["javac_sha256"].is_string());
        }
        bridge::package(&tools, &project, std::slice::from_ref(&lib), "-nested")?;
        assert_eq!(first, receipt()?);
        change(2)?;
        bridge::package(&tools, &project, std::slice::from_ref(&lib), "-nested")?;
        assert_ne!(initial, consumer()?);
        if first["javac_sha256"].is_string() {
            assert_ne!(first["javac_sha256"], receipt()?["javac_sha256"]);
        }
        let mut archive = ZipArchive::new(fs::File::open(&jar)?)?;
        assert!(archive.by_name("app/Consumer.class").is_ok());
        assert!(archive.by_name("app/Supplied.class").is_ok());
        assert!(archive.by_name(".author-classes.jar").is_err());
        assert!(archive.by_name("dep/Dependency.class").is_err());
        let mut nested = Vec::new();
        let name = "META-INF/jars/dep.jar";
        {
            let mut entry = archive.by_name(name)?;
            assert_eq!(entry.compression(), zip::CompressionMethod::Stored);
            entry.read_to_end(&mut nested)?;
        }
        assert_eq!(nested, bytes);

        // Both packaging and later verification must reject a different,
        // valid module even when the ZIP's own checksums are correct.
        let replacement = fixture()?;
        fs::write(&module, &replacement)?;
        let err = bridge::package(&tools, &project, &[lib], "-changed").unwrap_err();
        assert!(err.to_string().contains("SHA-256 mismatch"), "{err}");
        let changed = root.join("changed.jar");
        let mut output = ZipWriter::new(fs::File::create(&changed)?);
        for i in 0..archive.len() {
            let mut file = archive.by_index(i)?;
            let path = file.name()?;
            output.start_file(path.as_ref(), SimpleFileOptions::default())?;
            if path == name {
                output.write_all(&replacement)?;
            } else {
                std::io::copy(&mut file, &mut output)?;
            }
        }
        drop(output.finish()?);
        let err = bridge::inspect(&project, &changed).unwrap_err();
        assert!(err.to_string().contains("SHA-256 mismatch"), "{err}");
        Ok(())
    }
}
