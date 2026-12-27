use super::*;
use crate::tools::digest;
use std::{sync::Barrier, thread};
use tempfile::tempdir;

const PLATFORM: &str = "linux-x86_64";

#[test]
fn concurrent_native_exports_and_imports_preserve_pairs() -> Result<()> {
    let temp = tempdir()?;
    let dir = temp.path().join("native");
    write(&dir, PLATFORM, b"first", &digest(b"first"))?;
    let barrier = Barrier::new(6);
    let exercise = |id: u8| -> Result<()> {
        barrier.wait();
        for i in 0..8 {
            if id < 4 {
                let bytes = [id, i];
                write(&dir, PLATFORM, &bytes, &digest(&bytes))?;
            }
            let (bytes, receipt) = read(&dir, PLATFORM)?;
            assert_eq!(digest(&bytes), receipt);
        }
        Ok(())
    };
    thread::scope(|scope| {
        let jobs = (0..6)
            .map(|id| scope.spawn(move || exercise(id)))
            .collect::<Vec<_>>();
        for job in jobs {
            job.join().unwrap()?;
        }
        Ok::<_, anyhow::Error>(())
    })?;
    let (bytes, receipt) = read(&dir, PLATFORM)?;
    assert_eq!(digest(&bytes), receipt);
    assert_eq!(fs::read_dir(dir)?.count(), 3);
    Ok(())
}

#[test]
fn legacy_import_is_read_only_and_retries_first_publication() -> Result<()> {
    use std::cell::Cell;

    let temp = tempdir()?;
    let dir = temp.path();
    let output = dir.join("linux-x86_64.bin");
    fs::write(&output, b"old")?;
    fs::write(output.with_extension("txt"), "old")?;
    assert_eq!(read(dir, PLATFORM)?, (b"old".to_vec(), "old".into()));
    assert!(!dir.join(".locks").exists());
    let first = Cell::new(true);
    let bytes = publication::read(&output, || {
        let bytes = fs::read(&output)?;
        if first.replace(false) {
            // Publish after the unlocked read but before its lock recheck.
            write(dir, PLATFORM, b"new", "new")?;
        }
        Ok(bytes)
    })?;
    assert_eq!(bytes, b"new");
    Ok(())
}

#[test]
fn invalid_export_receipt_path_keeps_prior_binary() -> Result<()> {
    let temp = tempdir()?;
    let dir = temp.path();
    let binary = dir.join("linux-x86_64.bin");
    fs::write(&binary, b"old")?;
    fs::create_dir(binary.with_extension("txt"))?;
    assert!(write(dir, PLATFORM, b"new", "new").is_err());
    assert_eq!(fs::read(binary)?, b"old");
    assert_eq!(fs::read_dir(dir)?.count(), 3);
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn exchange_preserves_unchanged_files_and_private_publication_modes() -> Result<()> {
    // TODO: verify permission and identity semantics natively on Windows
    // and macOS. This test uses the Linux private output contract.
    use std::os::unix::fs::MetadataExt;

    let temp = tempdir()?;
    let dir = temp.path();
    write(dir, PLATFORM, b"old", "old")?;
    let files = ["linux-x86_64.bin", "linux-x86_64.txt"];
    let initial = files.map(|name| dir.join(name).metadata().unwrap());
    write(dir, PLATFORM, b"old", "old")?;
    for (name, prior) in files.into_iter().zip(initial) {
        let post = dir.join(name).metadata()?;
        assert_eq!(post.ino(), prior.ino());
        assert_eq!(post.modified()?, prior.modified()?);
        assert_eq!(post.mode() & 0o077, 0);
    }
    Ok(())
}

#[test]
fn invalid_lock_is_never_followed_or_replaced() -> Result<()> {
    let temp = tempdir()?;
    let dir = temp.path();
    let lock = dir.join(".locks/linux-x86_64.bin.lock");
    fs::create_dir_all(&lock)?;
    assert!(write(dir, PLATFORM, b"new", "new").is_err());
    assert!(read(dir, PLATFORM).is_err());
    assert!(lock.is_dir());
    assert_eq!(fs::read_dir(dir)?.count(), 1);
    Ok(())
}
