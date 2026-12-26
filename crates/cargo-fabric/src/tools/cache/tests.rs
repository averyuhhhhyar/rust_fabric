use super::*;
use crate::tools::{digest, staging::Entry};
use tempfile::tempdir;

#[test]
fn verify_uses_file_contents_and_preserves_downloads() -> Result<()> {
    let root = tempdir()?;
    let data = b"cached dependency";
    let dir = root.path().join("downloads").join(digest(data));
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("download.lock"), [])?;
    let jar = dir.join("library.jar");
    fs::write(&jar, data)?;
    assert_eq!(
        downloads(root.path(), true)?,
        Usage {
            count: 1,
            bytes: data.len() as u64
        }
    );
    fs::write(&jar, b"same size changed")?;
    assert!(downloads(root.path(), true).is_err());
    assert_eq!(cleanup(root.path(), true)?.abandoned.count, 0);
    assert!(jar.is_file());
    Ok(())
}

#[test]
fn cleanup_skips_live_work_and_only_removes_marked_abandoned_stages() -> Result<()> {
    let temp = tempdir()?;
    let root = temp.path();
    let lock = Entry::acquire(root, "download")?;
    let work = lock.stage()?.keep();
    let other = work.parent().unwrap().join("partial-user-data");
    fs::create_dir_all(&other)?;
    fs::write(other.join("keep"), b"keep")?;
    fs::write(work.join("payload"), b"data")?;
    assert_eq!(cleanup(root, true)?.busy, 1);
    assert!(work.is_dir());
    drop(lock);
    let available = cleanup(root, false)?.abandoned;
    assert_eq!(available.count, 1);
    assert!(available.bytes >= 4);
    assert!(work.is_dir());
    assert_eq!(cleanup(root, true)?.abandoned, available);
    assert!(!work.exists());
    assert!(other.join("keep").is_file());
    assert_eq!(cleanup(root, true)?.abandoned.count, 0);
    Ok(())
}

#[cfg(unix)]
#[test]
fn ignore_redirected_stages_and_reject_redirected_downloads() -> Result<()> {
    use std::os::unix::fs::symlink;
    let root = tempdir()?;
    let lock = Entry::acquire(root.path(), "download")?;
    let stage = lock.stage()?.keep();
    let external = root.path().join("other");
    fs::rename(&stage, &external)?;
    symlink(&external, &stage)?;
    drop(lock);
    assert_eq!(cleanup(root.path(), true)?.abandoned.count, 0);
    assert!(external.is_dir());
    symlink(&external, root.path().join("downloads"))?;
    assert!(downloads(root.path(), false).is_err());
    Ok(())
}
