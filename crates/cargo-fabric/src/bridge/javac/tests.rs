use super::*;
use crate::bridge::{publication::Pending, publication_lock};
use serde_json::json;
use std::time::{Duration, UNIX_EPOCH};

fn publish(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut pending = Pending::default();
    pending.write(path, bytes)?;
    pending.commit()
}

fn fixture(root: &Path, cp: &[PathBuf]) -> Result<Command> {
    let author = root.join(AUTHOR_INPUTS);
    // "author" is also a valid generated Java package.
    let package = root.join("author");
    fs::create_dir_all(&author)?;
    fs::create_dir_all(&package)?;
    fs::create_dir_all(root.join("classes"))?;
    let helper = author.join("Helper.java");
    let main = package.join("Main.java");
    fs::write(&helper, "package author; class Helper {}")?;
    fs::write(&main, "package author; public class Main extends Helper {}")?;
    let mut cmd = Command::new("unused");
    cmd.args(["--release", "25", "-proc:none", "-g:none", "-d"])
        .arg(root.join("classes"))
        .arg("-classpath")
        .arg(env::join_paths(cp)?)
        .arg(main)
        .arg(helper);
    Ok(cmd)
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn verified_compiler_policy_excludes_legacy_classes_but_ignores_native_bytes() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    let tools = Tools::in_directory(dir, true)?;
    let cp = tools.test_classpath();
    let source = dir.join("Main.java");
    fs::write(&source, b"class Main {}")?;
    let current = || -> Result<String> {
        let mut cmd = Command::new("javac");
        cmd.arg("-classpath")
            .arg(env::join_paths(&cp)?)
            .arg(&source);
        Inputs::from_command(&tools, cmd, dir, &cp, true)?
            .fingerprint
            .context("expected managed compiler key")
    };
    let mut args = vec![String::from("-classpath")];
    for entry in &cp {
        args.push(format!("jar:{}", tools.classpath_pin(entry).unwrap()));
    }
    args.push(format!("source:Main.java:{}", file_hash(&source)?));
    let key = |policy: &str| -> Result<String> {
        Ok(digest(&serde_json::to_vec(&(
            policy,
            tools.jdk_pin()?,
            &args,
        ))?))
    };
    let library = dir.join("libdemo.so");
    fs::write(&library, b"one")?;
    let verified = current()?;
    assert_ne!(verified, key("rust-fabric/javac/v1")?);
    assert_eq!(verified, key("rust-fabric/javac/v2-linux-verified")?);
    fs::write(&library, b"two")?;
    assert_eq!(verified, current()?);
    Ok(())
}

#[cfg(unix)]
#[test]
fn javac_source_identity_preserves_literal_backslashes() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let tools = Tools::in_directory(root, true)?;
    let cp = tools.test_classpath();
    let author = root.join(AUTHOR_INPUTS);
    fs::create_dir_all(author.join("app"))?;
    let key = |name: &str| -> Result<String> {
        let path = author.join(name);
        fs::write(&path, "package app; public class Main {}")?;
        let mut cmd = Command::new("javac");
        cmd.arg("-classpath").arg(env::join_paths(&cp)?).arg(path);
        Inputs::from_command(&tools, cmd, root, &cp, true)?
            .fingerprint
            .context("expected managed compiler key")
    };
    let valid = key("app/Main.java")?;
    assert_ne!(valid, key(r"app\Main.java")?);
    assert_eq!(valid, key("app/Main.java")?);
    Ok(())
}

#[test]
fn exact_java_inputs_and_source_archive() -> Result<()> {
    let first = tempfile::tempdir()?;
    let second = tempfile::tempdir()?;
    let tools = Tools::in_directory(first.path(), true)?;
    let cp = tools.test_classpath();
    assert_eq!(cp.len(), 2);
    let snapshot = |root: &Path, cp: &[PathBuf]| {
        Inputs::from_command(&tools, fixture(root, cp)?, root, cp, true)
    };
    let old = snapshot(first.path(), &cp)?;
    let same = snapshot(second.path(), &cp)?;
    assert!(old.fingerprint.is_some());
    assert_eq!(old.fingerprint, same.fingerprint);
    assert_eq!(old.archive()?, same.archive()?);
    let archive = zip::ZipArchive::new(Cursor::new(old.archive()?))?;
    assert_eq!(archive.len(), 1);
    assert!(archive.index_for_name("author/Main.java").is_some());

    let root = second.path();
    let cmd = fixture(root, &cp)?;
    fs::write(
        root.join(AUTHOR_INPUTS).join("Helper.java"),
        "package author; final class Helper {}",
    )?;
    let changed = Inputs::from_command(&tools, cmd, root, &cp, true)?;
    assert_ne!(old.fingerprint, changed.fingerprint);
    assert_eq!(old.archive()?, changed.archive()?);
    let cmd = fixture(root, &cp)?;
    fs::write(
        root.join("author/Main.java"),
        "package author; public class Main {}",
    )?;
    let changed = Inputs::from_command(&tools, cmd, root, &cp, true)?;
    assert_ne!(old.fingerprint, changed.fingerprint);
    assert_ne!(old.archive()?, changed.archive()?);
    let mut changed = fixture(root, &cp)?;
    changed.arg("-Werror");
    assert_ne!(
        old.fingerprint,
        Inputs::from_command(&tools, changed, root, &cp, true)?.fingerprint
    );
    let mut reversed = cp.clone();
    reversed.reverse();
    assert_ne!(old.fingerprint, snapshot(root, &reversed)?.fingerprint);
    // Mutability, ambient flags and uncontrolled classpaths disallow reuse.
    assert!(snapshot(root, &[root.to_owned()])?.fingerprint.is_none());
    assert!(snapshot(root, &[])?.fingerprint.is_none());
    assert!(
        Inputs::from_command(&tools, fixture(root, &cp)?, root, &cp, false)?
            .fingerprint
            .is_none()
    );
    Ok(())
}

#[test]
fn publish_is_idempotent_and_locked_per_variant() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let jar = tmp.path().join("demo.jar");
    let lock = publication_lock(&jar)?;
    let other = publication_lock(&tmp.path().join("demo-debug.jar"))?;
    let contender = fs::File::options()
        .write(true)
        .open(tmp.path().join(".locks/demo.jar.lock"))?;
    assert!(matches!(
        contender.try_lock(),
        Err(fs::TryLockError::WouldBlock)
    ));
    publish(&jar, b"original")?;
    fs::File::options()
        .write(true)
        .open(&jar)?
        .set_modified(UNIX_EPOCH + Duration::from_secs(1_000_000_000))?;
    let old = jar.metadata()?.modified()?;
    publish(&jar, b"original")?;
    assert_eq!(jar.metadata()?.modified()?, old);
    publish(&jar, b"new")?;
    assert_eq!(fs::read(&jar)?, b"new");
    drop((lock, other));
    contender.try_lock()?;
    Ok(())
}

#[cfg(unix)]
#[test]
fn publication_replaces_links_without_writing_the_target() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let real = tmp.path().join("outside");
    let link = tmp.path().join("output");
    fs::write(&real, b"unchanged")?;
    std::os::unix::fs::symlink(&real, &link)?;
    publish(&link, b"new")?;
    assert_eq!(fs::read(real)?, b"unchanged");
    assert!(!link.is_symlink());
    Ok(())
}

fn package_classes(
    path: &Path,
    mut classes: jar::Files<'static>,
    previous: Option<jar::Verified>,
) -> Result<String> {
    classes.insert("natives/demo/lib.so".into(), Cow::Owned(vec![7; 65537]));
    let mut pending = Pending::default();
    let hash = jar::stage(
        &mut pending,
        path,
        b"Manifest-Version: 1.0\r\n\r\n",
        &classes,
        previous,
    )?;
    pending.commit()?;
    Ok(hash)
}

#[test]
fn changed_inputs_defer_member_validation_and_reject_siblings() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("mod.jar");
    let supplied = jar::Files::new();
    let hash = package_classes(&path, jar::Files::new(), None)?;
    let old = json!({"javac_sha256":digest(b"before"), "jar_sha256":hash});
    publish(
        &path.with_extension("bindings.json"),
        &serde_json::to_vec(&old)?,
    )?;
    let key = digest(b"after");
    assert!(previous(&path, &key, &supplied, Some(("linux-x86_64", true))).is_err());
    let Reuse::Members(expected) = previous(&path, &key, &supplied, None)? else {
        anyhow::bail!("unexpected compiler hit");
    };
    assert_eq!(expected, hash);
    bounded_jar(&path, &expected)?;
    fs::write(&path, b"incomplete")?;
    assert!(bounded_jar(&path, &expected).is_err());
    Ok(())
}

#[test]
#[ignore = "uses managed JDK 25 and Fabric Loader"]
fn checked_java_reuse() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let tools = Tools::new(false)?;
    let cp = [tools.static_inputs()?[2].clone()];
    let mut cmd = tools.java("javac")?;
    cmd.args(fixture(dir, &cp)?.get_args());
    let old_source = "package author; public class Main extends Helper {
        static class Removed {}
        Object value = new Object() {};
    }";
    fs::write(dir.join("author/Main.java"), old_source)?;
    let mut input = Inputs::collect(&tools, cmd, dir, &cp)?;
    let supplied = jar::Files::new();
    let jar = dir.join("mod.jar");
    let classes = input.compile(&jar, &supplied, None)?.classes;
    assert!(classes.contains_key("author/Main$Removed.class"));
    assert!(classes.contains_key("author/Main$1.class"));
    let Some(key) = input.fingerprint.clone() else {
        ensure!(!clean_environment(), "missing managed JDK fingerprint");
        return Ok(());
    };
    let hash = package_classes(&jar, classes.clone(), None)?;
    let report = jar.with_extension("bindings.json");
    let receipt = json!({"javac_sha256": key, "jar_sha256":hash, "sources":{"sha256":"old"}});
    publish(&report, &serde_json::to_vec(&receipt)?)?;
    // Poison the compiler command and the staging area to prove the hit
    // really came from the receipt and the JAR alone.
    input.compiler = Command::new(dir.join("no-such-compiler"));
    fs::remove_dir_all(&input.dir)?;
    exercise_sibling(&mut input, dir, &classes, &key)?;
    assert_eq!(input.compile(&jar, &supplied, None)?.classes, classes);
    // Resource-only updates repack generated assets with the same verified classes,
    // even when the previous archive had its own generated resources.
    for name in ["Gem", "New Gem"] {
        let compiled = input.compile(&jar, &supplied, None)?;
        assert_eq!(compiled.classes, classes);
        let mut updated = compiled.classes;
        let mut assets = crate::native::assets::Assets::default();
        let record = serde_json::to_vec(&("item", "amber:gem", [("en_us", name)]))?;
        let data = data_encoding::BASE64_NOPAD.encode(&record);
        assets.scan(
            format!("__rustfabric_asset_v1[{data}]__").as_bytes(),
            "amber",
            |key| key == "content.items",
        )?;
        assets.package(&mut updated)?;
        let hash = package_classes(&jar, updated, compiled.previous)?;
        let mut changed = receipt.clone();
        changed["jar_sha256"] = json!(hash);
        publish(&report, &serde_json::to_vec(&changed)?)?;
        let mut archive = ZipArchive::new(fs::File::open(&jar)?)?;
        let lang: Value =
            serde_json::from_reader(archive.by_name("assets/amber/lang/en_us.json")?)?;
        assert_eq!(lang["item.amber.gem"], name);
    }
    // Compile a changed source in a fresh staging directory. Removed inner
    // and anonymous classes must not survive either selection or repacking.
    let next = dir.join("next");
    let mut cmd = tools.java("javac")?;
    cmd.args(fixture(&next, &cp)?.get_args());
    let mut changed = Inputs::collect(&tools, cmd, &next, &cp)?;
    assert_ne!(changed.fingerprint, input.fingerprint);
    let rebuilt = changed.compile(&jar, &supplied, None)?;
    assert!(rebuilt.previous.is_some() && rebuilt.source_hash.is_none());
    assert_eq!(rebuilt.classes.len(), 2);
    assert!(rebuilt.classes.contains_key("author/Helper.class"));
    assert_ne!(
        rebuilt.classes["author/Main.class"],
        classes["author/Main.class"]
    );
    let clean = package_classes(&next.join("clean.jar"), rebuilt.classes.clone(), None)?;
    let updated = package_classes(&jar, rebuilt.classes, rebuilt.previous)?;
    assert_eq!(updated, clean);
    publish(&report, b"{")?;
    assert!(input.compile(&jar, &supplied, None).is_err());
    publish(&report, &serde_json::to_vec(&receipt)?)?;
    publish(&jar, b"truncated")?;
    assert!(input.compile(&jar, &supplied, None).is_err());
    let mut recovery = tools.java("javac")?;
    recovery.args(fixture(dir, &cp)?.get_args());
    fs::write(dir.join("author/Main.java"), old_source)?;
    input.compiler = recovery;
    assert_eq!(input.compile(&jar, &supplied, None)?.classes, classes);
    Ok(())
}

#[test]
fn staged_classpath_requires_self_contained_jars() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let tmp = dir.path();
    let tools = Tools::in_directory(tmp, true)?;
    let dep = tmp.join("META-INF/jars/dep.jar");
    fs::create_dir_all(dep.parent().unwrap())?;
    let key = |path: &Path| -> Result<Option<String>> {
        let cp = [path.to_owned()];
        Ok(Inputs::from_command(&tools, fixture(tmp, &cp)?, tmp, &cp, true)?.fingerprint)
    };
    let write = |entries: &[(&str, &[u8])]| -> Result<()> {
        let mut zip = ZipWriter::new(fs::File::create(&dep)?);
        for &(name, bytes) in entries {
            zip.start_file(name, SimpleFileOptions::default())?;
            zip.write_all(bytes)?;
        }
        zip.finish()?;
        Ok(())
    };
    write(&[("dep/Helper.class", b"one")])?;
    let first = key(&dep)?.context("expected staged JAR key")?;
    let external = tmp.join("unmanaged.jar");
    fs::copy(&dep, &external)?;
    assert!(key(&external)?.is_none());
    write(&[("dep/Helper.class", b"two")])?;
    assert_ne!(first, key(&dep)?.unwrap());
    let manifest = "META-INF/MANIFEST.MF";
    for paths in [
        b"Class-Path: extra.jar\n".as_slice(),
        b"Manifest-Version: 1.0\rcLASs-PaTH: ../other.jar\r",
        b"Manifest-Version: 1.0\r\nClass-Path: ex\r\n tra.jar\r\n",
    ] {
        write(&[(manifest, paths)])?;
        assert!(key(&dep)?.is_none());
    }
    write(&[("meta-inf/index.list", b"extra.jar")])?;
    assert!(key(&dep)?.is_none());
    write(&[(manifest, b""), ("meta-inf/manifest.mf", b"")])?;
    assert!(key(&dep)?.is_none());
    Ok(())
}

#[test]
fn damaged_sources_archive_is_repaired_independently() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let tools = Tools::in_directory(dir, true)?;
    let cp = tools.test_classpath();
    let input = Inputs::from_command(&tools, fixture(dir, &cp)?, dir, &cp, true)?;
    let target = dir.join("mod.sources.zip");
    let publish_archive = |previous| -> Result<String> {
        let mut pending = Pending::default();
        let hash = input.stage_archive(&mut pending, &target, previous)?;
        pending.commit()?;
        Ok(hash)
    };
    let hash = publish_archive(None)?;
    for damage in [false, true] {
        if damage {
            fs::write(&target, b"changed")?;
        } else {
            fs::remove_file(&target)?;
        }
        assert_eq!(publish_archive(Some(hash.clone()))?, hash);
        assert_eq!(file_hash(&target)?, hash);
    }
    Ok(())
}

#[test]
fn sibling_requires_exact_host_layout() -> Result<()> {
    let host = crate::tools::platform();
    let dev = Variant {
        platform: &host,
        suffix: "-dev",
    };
    let jar = Path::new("mod-dev-1.0-dev.jar");
    assert_eq!(
        dev.sibling(jar),
        Some((PathBuf::from(format!("mod-dev-1.0-{host}.jar")), false))
    );
    assert_eq!(dev.sibling(Path::new("mod.jar")), None);
    assert_eq!(
        Variant {
            platform: "foreign",
            suffix: "-dev"
        }
        .sibling(jar),
        None
    );
    assert_eq!(
        Variant {
            platform: &host,
            suffix: "-checked"
        }
        .sibling(Path::new("mod-checked.jar")),
        None
    );
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("large");
    fs::write(&path, b"1234")?;
    assert!(bounded_read(&path, 3).is_err());
    Ok(())
}

// Called with real generated classes and an unavailable compiler. A cache
// miss cannot silently succeed by launching another javac.
fn exercise_sibling(
    input: &mut Inputs,
    root: &Path,
    classes: &jar::Files<'_>,
    key: &str,
) -> Result<()> {
    let host = crate::tools::platform();
    let portable = format!("-{host}");
    let dev = root.join("demo-dev.jar");
    let target = root.join(format!("demo{portable}.jar"));
    let supplied = jar::Files::new();
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in classes {
        zip.start_file(name.as_str(), SimpleFileOptions::default())?;
        zip.write_all(bytes)?;
    }
    let bytes = zip.finish()?.into_inner();
    let doc = |native: bool| {
        json!({
            "javac_sha256": key,
            "jar_sha256": digest(&bytes),
            "generated_classes": generated_classes(classes),
            "sources": {"sha256": "sibling-only"},
            "platforms": [host],
            "compilation": {"native_cpu": native, "profile": if native { "dev" } else { "release" }}
        })
    };
    let report = dev.with_extension("bindings.json");
    publish(&dev, &bytes)?;
    let compile = |input: &mut Inputs, jar: &Path, suffix: &str| {
        input.compile(
            jar,
            &supplied,
            Some(Variant {
                platform: &host,
                suffix,
            }),
        )
    };
    for (field, value) in [
        ("platforms", json!(["foreign"])),
        ("compilation", doc(false)["compilation"].clone()),
        ("jar_sha256", json!("torn")),
        ("javac_sha256", json!("changed")),
        ("generated_classes", json!([])),
    ] {
        let mut wrong = doc(true);
        wrong[field] = value;
        publish(&report, &serde_json::to_vec(&wrong)?)?;
        assert!(compile(input, &target, &portable).is_err(), "{field}");
    }
    publish(&report, &serde_json::to_vec(&doc(true))?)?;
    #[cfg(unix)]
    {
        let real = root.join("saved.jar");
        fs::rename(&dev, &real)?;
        std::os::unix::fs::symlink(&real, &dev)?;
        assert!(compile(input, &target, &portable).is_err());
        fs::remove_file(&dev)?;
        fs::rename(&real, &dev)?;
    }
    let managed = input.fingerprint.take();
    assert!(compile(input, &target, &portable).is_err());
    input.fingerprint = managed;
    let hit = compile(input, &target, &portable)?;
    assert_eq!(&hit.classes, classes);
    assert!(hit.previous.is_none() && hit.source_hash.is_none());
    assert!(!target.try_exists()?);
    publish(&target, &bytes)?;
    publish(
        &target.with_extension("bindings.json"),
        &serde_json::to_vec(&doc(false))?,
    )?;
    assert!(compile(input, &target, &portable)?.previous.is_some());
    fs::remove_file(&dev)?;
    let reverse = compile(input, &dev, "-dev")?;
    assert_eq!(&reverse.classes, classes);
    assert!(reverse.previous.is_none() && reverse.source_hash.is_none());
    Ok(())
}
