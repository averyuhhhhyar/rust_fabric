use fabric_codegen::{stage_if_changed, write_if_changed};
use std::{fs, time::SystemTime};

#[test]
fn staged_output_is_invisible_until_persisted() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("bindings.rs");
    fs::write(&path, b"old")?;
    assert!(stage_if_changed(&path, b"old")?.is_none());
    let staged = stage_if_changed(&path, b"new")?.expect("changed file");
    assert_eq!(fs::read(&path)?, b"old");
    drop(staged);
    assert_eq!(fs::read_dir(dir.path())?.count(), 1);
    assert_eq!(fs::read(&path)?, b"old");
    stage_if_changed(&path, b"new")?
        .expect("changed file")
        .persist(&path)?;
    assert_eq!(fs::read(&path)?, b"new");
    Ok(())
}

#[test]
fn identical_contents_retain_mtime_and_size_is_not_an_identity() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("generated.rs");
    let mut bytes = vec![3; 16_385];
    write_if_changed(&file, &bytes)?;
    fs::File::options()
        .write(true)
        .open(&file)?
        .set_modified(SystemTime::UNIX_EPOCH)?;
    let first = file.metadata()?.modified()?;
    write_if_changed(&file, &bytes)?;
    assert_eq!(file.metadata()?.modified()?, first);
    bytes[16_384] = 1;
    write_if_changed(&file, &bytes)?;
    assert_eq!(fs::read(&file)?, bytes);
    write_if_changed(&file, &[])?;
    assert_eq!(fs::read_dir(dir.path())?.count(), 1);
    assert_eq!(fs::metadata(file)?.len(), 0);
    Ok(())
}

#[cfg(unix)]
#[test]
fn do_not_treat_a_symlink_as_a_published_file() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let original = dir.path().join("original");
    fs::write(&original, b"same")?;
    let output = dir.path().join("report");
    std::os::unix::fs::symlink(&original, &output)?;
    write_if_changed(&output, b"same")?;
    assert!(!output.is_symlink());
    write_if_changed(&output, b"different")?;
    assert_eq!(fs::read(original)?, b"same");
    Ok(())
}
