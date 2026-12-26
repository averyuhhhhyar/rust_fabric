use super::*;
use crate::bridge::{publication_lock, publish};
use serde_json::json;
use std::time::{Duration, UNIX_EPOCH};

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

#[test]
#[ignore = "uses managed JDK 25 and Fabric Loader"]
fn checked_java_reuse() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let tools = Tools::new(false)?;
    let cp = [tools.static_inputs()?[2].clone()];
    let mut cmd = tools.java("javac")?;
    cmd.args(fixture(dir, &cp)?.get_args());
    let mut input = Inputs::collect(&tools, cmd, dir, &cp)?;
    let jar = dir.join("mod.jar");
    let classes = input.compile(&jar)?.classes;
    assert_eq!(classes.len(), 2);
    let Some(key) = input.fingerprint.clone() else {
        ensure!(!clean_environment(), "missing managed JDK fingerprint");
        return Ok(());
    };
    let mut zip = ZipWriter::new(fs::File::create(&jar)?);
    for (name, bytes) in &classes {
        zip.start_file(name.as_str(), SimpleFileOptions::default())?;
        zip.write_all(bytes)?;
    }
    zip.finish()?;
    let report = jar.with_extension("bindings.json");
    let receipt = json!({"javac_sha256": key, "jar_sha256":digest(&fs::read(&jar)?)});
    publish(&report, &serde_json::to_vec(&receipt)?)?;
    // Poison the compiler command and the staging area to prove the hit
    // really came from the receipt and the JAR alone.
    input.compiler = Command::new(dir.join("no-such-compiler"));
    fs::remove_dir_all(&input.dir)?;
    assert_eq!(input.compile(&jar)?.classes, classes);
    assert!(previous(&jar, "stale").is_err());
    publish(&report, b"{")?;
    assert!(input.compile(&jar).is_err());
    publish(&report, &serde_json::to_vec(&receipt)?)?;
    publish(&jar, b"truncated")?;
    assert!(input.compile(&jar).is_err());
    let mut recovery = tools.java("javac")?;
    recovery.args(fixture(dir, &cp)?.get_args());
    input.compiler = recovery;
    assert_eq!(input.compile(&jar)?.classes, classes);
    Ok(())
}
