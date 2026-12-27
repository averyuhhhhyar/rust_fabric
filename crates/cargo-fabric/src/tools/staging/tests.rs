use super::*;
use crate::tools::{Download, Tools};
use std::{
    io::Write,
    sync::{
        Barrier,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
};
use tempfile::tempdir;
use zip::{ZipWriter, write::SimpleFileOptions};

const INPUTS: &[&str] = &["bin/compiler", "lib/modules"];

fn build(root: &Path) -> Result<PathBuf> {
    for file in INPUTS {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, b"tool")?;
    }
    Ok(root.to_owned())
}

#[test]
fn competing_installers_unpack_only_once() -> Result<()> {
    let temp = tempdir()?;
    let home = temp.path().canonicalize()?;
    let calls = AtomicUsize::new(0);
    let start = Barrier::new(12);
    thread::scope(|scope| {
        let jobs = (0..12)
            .map(|_| {
                scope.spawn(|| {
                    start.wait();
                    publish(&home, "example", INPUTS, |root| {
                        calls.fetch_add(1, Ordering::Relaxed);
                        build(root)
                    })
                })
            })
            .collect::<Vec<_>>();
        for job in jobs {
            assert_eq!(job.join().unwrap().unwrap(), home.join("example"));
        }
    });
    assert_eq!(calls.into_inner(), 1);
    assert!(ready(&home.join("example"), INPUTS)?);
    Ok(())
}

#[test]
fn malformed_install_never_publishes_and_repair_preserves_existing_data() -> Result<()> {
    let temp = tempdir()?;
    let home = temp.path().canonicalize()?;
    let dest = home.join("example");
    let incomplete = |root: &Path| {
        build(root)?;
        fs::write(root.join(INPUTS[1]), [])?;
        Ok(root.to_owned())
    };
    assert!(publish(&home, "example", INPUTS, incomplete).is_err());
    assert!(!dest.exists());
    incomplete(&dest)?;
    fs::write(dest.join("local"), b"keep")?;
    assert!(publish(&home, "example", INPUTS, incomplete).is_err());
    assert!(dest.join("local").is_file());
    assert_eq!(publish(&home, "example", INPUTS, build)?, dest);
    assert!(ready(&dest, INPUTS)?);
    let old = fs::read_dir(&home)?
        .filter_map(Result::ok)
        .map(|e| e.path().join("example/local"))
        .find(|f| f.is_file())
        .context("lost original")?;
    assert_eq!(fs::read(old)?, b"keep");
    Ok(())
}

#[test]
fn next_lock_owner_removes_only_interrupted_work() -> Result<()> {
    let temp = tempdir()?;
    let lock = Entry::acquire(temp.path(), "example")?;
    let stale = lock.stage()?.keep();
    let other = lock.dir.join("partial-other");
    fs::create_dir(&other)?;
    fs::write(other.join("mine"), b"keep")?;
    let independent = Entry::acquire(temp.path(), "separate")?;
    let live = independent.stage()?;
    drop(lock);
    let _retry = Entry::acquire(temp.path(), "example")?;
    assert!(!stale.exists());
    assert!(other.join("mine").is_file());
    assert!(live.path().exists());
    Ok(())
}

#[test]
fn interrupted_payload_cleanup_can_be_retried() -> Result<()> {
    let temp = tempdir()?;
    let lock = Entry::acquire(temp.path(), "jdk")?;
    let stage = lock.stage()?.keep();
    let payload = build(&stage.join("payload"))?;
    let error = remove_with(&stage, |child| {
        assert_eq!(child.path(), payload);
        fs::remove_file(payload.join(INPUTS[0]))?;
        Err(io::ErrorKind::Interrupted.into())
    })
    .unwrap_err();
    assert_eq!(
        error.downcast::<io::Error>()?.kind(),
        io::ErrorKind::Interrupted
    );
    assert!(owned(&stage)?);
    assert!(payload.join(INPUTS[1]).is_file());

    // Losing the process after the marker is removed leaves at most an
    // empty directory. It cannot be distinguished from unrelated data.
    let empty = lock.stage()?.keep();
    fs::remove_file(empty.join(OWNER))?;
    drop(lock);
    let _next = Entry::acquire(temp.path(), "jdk")?;
    assert!(!stage.exists());
    assert!(empty.is_dir());
    Ok(())
}

#[test]
fn stage_drop_removes_only_unpublished_files() -> Result<()> {
    let temp = tempdir()?;
    let lock = Entry::acquire(temp.path(), "example")?;
    let stage = lock.stage()?;
    let dir = stage.path().to_owned();
    let published = temp.path().join("installed");
    fs::rename(build(&dir.join("payload"))?, &published)?;
    fs::write(dir.join("scratch"), b"temporary")?;
    #[cfg(unix)]
    std::os::unix::fs::symlink(&published, dir.join("link"))?;
    drop(stage);
    assert!(!dir.exists());
    assert_eq!(fs::read(published.join(INPUTS[0]))?, b"tool");
    Ok(())
}

#[cfg(unix)]
#[test]
fn stage_drop_skips_a_redirected_root() -> Result<()> {
    let temp = tempdir()?;
    let lock = Entry::acquire(temp.path(), "example")?;
    let stage = lock.stage()?;
    let target = temp.path().join("external");
    fs::rename(stage.path(), &target)?;
    fs::write(target.join("local"), b"keep")?;
    std::os::unix::fs::symlink(&target, stage.path())?;
    drop(stage);
    assert_eq!(fs::read(target.join("local"))?, b"keep");
    assert!(target.join(OWNER).is_file());
    Ok(())
}

#[test]
fn concurrent_verified_downloads_do_not_need_a_writer() -> Result<()> {
    let temp = tempdir()?;
    let tools = Tools::in_directory(temp.path(), true)?;
    let dep = Download("https://example.invalid/file.jar".into(), digest(b"jar"));
    let dir = tools.root.join("downloads").join(&dep.1);
    fs::create_dir_all(&dir)?;
    let path = dir.join("file.jar");
    fs::write(&path, b"jar")?;
    thread::scope(|scope| -> Result<()> {
        let readers = (0..4)
            .map(|_| scope.spawn(|| tools.download(&dep)))
            .collect::<Vec<_>>();
        for reader in readers {
            assert_eq!(reader.join().unwrap()?, path);
        }
        Ok(())
    })?;
    assert!(!dir.join("download.lock").exists());
    assert!(!tools.root.join(AREA).exists());
    Ok(())
}

#[test]
fn verified_hit_does_not_reclaim_neighboring_work() -> Result<()> {
    let temp = tempdir()?;
    let tools = Tools::in_directory(temp.path(), true)?;
    let dep = Download("https://example.invalid/file.jar".into(), digest(b"jar"));
    let dir = tools.root.join("downloads").join(&dep.1);
    fs::create_dir_all(&dir)?;
    let path = dir.join("file.jar");
    fs::write(&path, b"jar")?;
    let entry = Entry::acquire(&tools.root, &dep.1)?;
    let stage = entry.stage()?.keep();
    drop(entry);
    assert_eq!(tools.download(&dep)?, path);
    assert!(stage.is_dir());
    let _retry = Entry::acquire(&tools.root, &dep.1)?;
    assert!(!stage.exists());
    Ok(())
}

#[test]
fn offline_miss_reclaims_interrupted_download_without_publishing_it() -> Result<()> {
    let temp = tempdir()?;
    let tools = Tools::in_directory(temp.path(), true)?;
    let dep = Download("https://example.invalid/file.jar".into(), digest(b"jar"));
    let entry = Entry::acquire(&tools.root, &dep.1)?;
    let stage = entry.stage()?.keep();
    fs::write(stage.join("file.jar"), b"jar")?;
    drop(entry);
    let error = tools.download(&dep).unwrap_err();
    assert!(error.to_string().contains("missing verified cache entry"));
    assert!(!stage.exists());
    assert!(
        !tools
            .root
            .join("downloads")
            .join(&dep.1)
            .join("file.jar")
            .exists()
    );
    Ok(())
}

#[test]
fn interrupted_validation_rechecks_the_published_replacement() -> Result<()> {
    let temp = tempdir()?;
    let home = temp.path().canonicalize()?;
    let dest = home.join("example");
    fs::create_dir(&dest)?;
    let old = dest.join("legacy");
    fs::write(&old, b"incomplete")?;
    let replacement = build(&home.join("replacement"))?;
    let validated = publish_checked(
        &home,
        "example",
        |path| {
            // Deterministically model a competing publisher replacing the
            // directory between two filesystem calls, without timing sleeps.
            if old.is_file() {
                fs::rename(&dest, home.join("recovered"))?;
                fs::rename(&replacement, &dest)?;
                fs::read(&old).context("reading previous generation")?;
            }
            ready(path, INPUTS)
        },
        |_| panic!("replacement should be reused"),
    )?;
    assert_eq!(validated, dest);
    assert!(ready(&dest, INPUTS)?);
    assert!(published(Err(io::Error::from(io::ErrorKind::PermissionDenied).into())).is_err());
    Ok(())
}

#[test]
fn offline_install_verifies_zip_before_reuse() -> Result<()> {
    let temp = tempdir()?;
    let tools = Tools::in_directory(temp.path(), true)?;
    let mut writer = ZipWriter::new(io::Cursor::new(Vec::new()));
    for name in INPUTS {
        writer.start_file(format!("tool/{name}"), SimpleFileOptions::default())?;
        writer.write_all(b"value")?;
    }
    let bytes = writer.finish()?.into_inner();
    let dep = Download(
        "https://example.invalid/compiler.zip".into(),
        digest(&bytes),
    );
    let dir = tools.root.join("downloads").join(&dep.1);
    fs::create_dir_all(&dir)?;
    let cached = dir.join("compiler.zip");

    // A broken layout and a stale extraction must not block offline repair.
    let slot = format!("example-{}", &dep.1[..16]);
    let broken = tools.root.join(&slot);
    fs::create_dir(&broken)?;
    fs::write(broken.join("bin"), b"keep")?;
    let entry = Entry::acquire(&tools.root, &slot)?;
    let stale = entry.stage()?.keep();
    build(&stale.join("payload"))?;
    drop(entry);

    fs::write(&cached, b"bad")?;
    let error = tools.install("example", &dep, INPUTS).unwrap_err();
    assert!(error.to_string().contains("missing verified cache entry"));
    assert!(!stale.exists());
    assert_eq!(fs::read(broken.join("bin"))?, b"keep");

    fs::write(&cached, bytes)?;
    let path = tools.install("example", &dep, INPUTS)?;
    assert_eq!(path, broken);
    let backup = fs::read_dir(&tools.root)?
        .filter_map(Result::ok)
        .map(|entry| entry.path().join(&slot).join("bin"))
        .find(|path| path.is_file())
        .context("lost original bin")?;
    assert_eq!(fs::read(backup)?, b"keep");
    for name in INPUTS {
        assert_eq!(fs::read(path.join(name))?, b"value");
    }
    fs::remove_file(&cached)?;
    assert_eq!(tools.install("example", &dep, INPUTS)?, path);
    Ok(())
}

#[cfg(unix)]
#[test]
fn validate_relative_license_links_and_reject_external_targets() -> Result<()> {
    use std::os::unix::fs::symlink;
    let temp = tempdir()?;
    let home = temp.path().canonicalize()?;
    let tree = home.join("tool");
    build(&tree)?;
    symlink("../lib/modules", tree.join("bin/license"))?;
    assert_eq!(single_root(&home)?, tree);
    symlink("../..", tree.join("escape"))?;
    assert!(single_root(&home).is_err());
    symlink(&tree, home.join("redirect"))?;
    assert!(publish(&home, "redirect", INPUTS, build).is_err());
    Ok(())
}

#[test]
fn offline_linker_restores_missing_inputs() -> Result<()> {
    let temp = tempdir()?;
    let tools = Tools::in_directory(temp.path(), true)?;
    for target in ["macos-x86_64", "macos-aarch64"] {
        let home = tools.link_inputs(target)?;
        for name in ["libc.tbd", "libm.tbd", "libSystem.tbd", "libiconv.tbd"] {
            let input = home.join(name);
            let original = fs::read_to_string(&input)?;
            let library = if name == "libiconv.tbd" {
                "libiconv.2"
            } else {
                // LLVM can lower repeated non-byte stores to these libSystem calls.
                for width in [4, 8, 16] {
                    let symbol = format!("_memset_pattern{width}");
                    assert!(
                        original.split([',', ' ', '\n']).any(|word| word == symbol),
                        "{target} {name} lacks {symbol}"
                    );
                }
                "libSystem.B"
            };
            assert!(original.contains(&format!("install-name: '/usr/lib/{library}.dylib'")));
            fs::remove_file(&input)?;
            assert_eq!(tools.link_inputs(target)?, home);
            assert_eq!(fs::read_to_string(input)?, original);
        }
    }
    assert!(tools.link_inputs("other").is_err());
    Ok(())
}

/// Compile neither Java nor Rust during the race. Read the real pinned
/// archives from the user's verified cache without changing installed homes.
#[test]
#[ignore = "requires the managed JDK and Gradle archives in the offline cache"]
fn checked_tool_install() -> Result<()> {
    let original = Tools::new(true)?;
    let temp = tempdir()?;
    let isolated = Tools::in_directory(temp.path(), true)?;
    let jdk = &original.manifest.jdk[&crate::tools::platform()];
    ensure!(
        std::env::var_os("RUST_FABRIC_JDK").is_none(),
        "unset RUST_FABRIC_JDK to exercise the managed JDK"
    );
    for dep in [jdk, &original.manifest.gradle] {
        let path = original.download(dep)?;
        let dest = isolated.root.join(path.strip_prefix(&original.root)?);
        fs::create_dir_all(dest.parent().unwrap())?;
        fs::copy(path, dest)?;
    }
    thread::scope(|scope| {
        let jobs = (0..4)
            .map(|_| {
                scope.spawn(|| -> Result<_> { Ok((isolated.jdk()?, isolated.gradle_home()?)) })
            })
            .collect::<Vec<_>>();
        let expected = (isolated.jdk()?, isolated.gradle_home()?);
        for job in jobs {
            assert_eq!(job.join().unwrap()?, expected);
        }
        Ok::<_, anyhow::Error>(())
    })?;
    crate::tools::run(isolated.java("javac")?.arg("-version"))?;
    crate::tools::run(isolated.gradle()?.arg("--version"))
}
