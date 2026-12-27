use super::jar;
use crate::publication::Pending;
use anyhow::Result;
use std::{
    fs,
    time::{Duration, UNIX_EPOCH},
};
use tempfile::NamedTempFile;

#[test]
fn failed_receipt_preflight_keeps_previous_jar_and_sources() -> Result<()> {
    let root = tempfile::tempdir()?;
    let output = root.path().join("demo.jar");
    let source = output.with_extension("java");
    let receipt = output.with_extension("bindings.json");
    fs::write(&source, b"old java")?;
    fs::write(&output, b"old jar")?;
    let mut pending = Pending::default();
    pending.write(&source, b"new java")?;
    jar::stage(
        &mut pending,
        &output,
        b"Manifest-Version: 1.0\r\n\r\n",
        &jar::Files::new(),
        None,
    )?;
    pending.write(&receipt, b"new receipt")?;
    fs::create_dir(&receipt)?;
    assert!(pending.commit().is_err());
    assert_eq!(fs::read(&source)?, b"old java");
    assert_eq!(fs::read(&output)?, b"old jar");
    assert_eq!(fs::read_dir(root.path())?.count(), 3);
    Ok(())
}

#[test]
fn abandoned_initial_package_has_no_visible_outputs() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut pending = Pending::default();
    for name in ["demo.sources.zip", "demo.java", "demo.commands.java"] {
        let path = root.path().join(name);
        pending.write(&path, name.as_bytes())?;
        assert!(!path.exists());
    }
    drop(pending);
    assert_eq!(fs::read_dir(root.path())?.count(), 0);
    Ok(())
}

#[test]
fn changed_files_are_repaired_without_replacing_unchanged_diagnostics() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut pending = Pending::default();
    let stamp = UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    for suffix in ["java", "commands.java", "sources.zip", "bindings.json"] {
        let path = root.path().join(format!("demo.{suffix}"));
        fs::write(&path, suffix)?;
        let handle = fs::File::options().write(true).open(&path)?;
        handle.set_modified(stamp)?;
        pending.write(&path, suffix.as_bytes())?;
    }
    let changed = root.path().join("other.sources.zip");
    fs::write(&changed, b"stale")?;
    pending.write(&changed, b"fixed")?;
    assert_eq!(pending.staged_count(), 1);
    pending.commit()?;
    assert_eq!(fs::read(&changed)?, b"fixed");
    for entry in fs::read_dir(root.path())? {
        let entry = entry?;
        if entry.path() != changed {
            assert_eq!(entry.metadata()?.modified()?, stamp);
        }
    }
    Ok(())
}

#[test]
fn failed_replace_never_advances_the_receipt() -> Result<()> {
    let root = tempfile::tempdir()?;
    let receipt = root.path().join("demo.bindings.json");
    fs::write(&receipt, b"previous")?;
    // Model a parent directory disappearing while its output is staged.
    // The final path is absent at preflight, but persist itself will fail.
    let mut pending = Pending::default();
    let missing = root.path().join("missing/demo.jar");
    pending.push_jar(&missing, NamedTempFile::new_in(root.path())?);
    pending.write(&receipt, b"updated")?;
    let err = pending.commit().unwrap_err();
    assert!(err.to_string().contains("publishing"));
    drop(err);
    assert_eq!(fs::read(&receipt)?, b"previous");
    assert_eq!(fs::read_dir(root.path())?.count(), 1);
    Ok(())
}

#[test]
fn concurrent_writers_publish_matching_jar_and_receipt() -> Result<()> {
    use crate::{bridge::publication_lock, tools::file_hash};
    use std::{sync::Barrier, thread};

    let root = tempfile::tempdir()?;
    let jar = root.path().join("demo.jar");
    let source = jar.with_extension("java");
    let receipt = jar.with_extension("bindings.json");
    let gate = Barrier::new(4);
    let produce = |value: u8| -> Result<()> {
        gate.wait();
        let _lock = publication_lock(&jar)?;
        let mut pending = Pending::default();
        pending.write(&source, &[value])?;
        let mut files = jar::Files::new();
        files.insert("content".into(), vec![value].into());
        let hash = jar::stage(
            &mut pending,
            &jar,
            b"Manifest-Version: 1.0\r\n\r\n",
            &files,
            None,
        )?;
        pending.write(&receipt, hash.as_bytes())?;
        pending.commit()?;
        assert_eq!(fs::read(&source)?, [value]);
        assert_eq!(file_hash(&jar)?, fs::read_to_string(&receipt)?);
        Ok(())
    };
    thread::scope(|scope| {
        let writers = (0..4)
            .map(|value| scope.spawn(move || produce(value)))
            .collect::<Vec<_>>();
        for writer in writers {
            writer.join().unwrap()?;
        }
        Ok(())
    })
}
