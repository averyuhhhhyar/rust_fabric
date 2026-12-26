use fabric_codegen::write_if_changed;
use std::{fs, time::SystemTime};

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
