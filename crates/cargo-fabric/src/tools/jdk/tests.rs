use super::*;
use std::os::unix::fs::{PermissionsExt, symlink};
use tempfile::tempdir;

fn fixture(dir: &Path) -> Result<Inputs> {
    let mut inputs = BTreeMap::new();
    for name in [
        "bin/java",
        "bin/javac",
        "lib/modules",
        "lib/server/libjvm.so",
    ] {
        let path = dir.join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(&path, name)?;
        if name.starts_with("bin/") {
            fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
        }
        inputs.insert(name.into(), digest(name.as_bytes()));
    }
    Ok(Inputs {
        archive: "fixture".into(),
        inputs,
    })
}

#[test]
fn archive_and_selected_inputs_stay_in_sync() -> Result<()> {
    let temp = tempdir()?;
    let tools = Tools::in_directory(temp.path(), true)?;
    let pins = Inputs::pinned(tools.jdk_pin()?)?;
    assert!(Inputs::pinned("different archive").is_err());
    assert!(pins.complete());
    for name in [
        "bin/java",
        "bin/javac",
        "lib/modules",
        "lib/server/libjvm.so",
    ] {
        let mut changed = Inputs::pinned(tools.jdk_pin()?)?;
        changed.inputs.remove(name);
        assert!(!changed.complete());
        changed.inputs.insert(name.into(), String::new());
        assert!(!changed.complete());
    }
    assert!(!verify(&tools)?);
    let dir = tools.root.join(format!("jdk-{}", &tools.jdk_pin()?[..16]));
    fixture(&dir)?;
    assert!(verify(&tools).is_err());
    assert!(
        tools
            .install("jdk", &tools.manifest.jdk["linux-x86_64"], &[])
            .is_err()
    );
    assert_eq!(fs::read(dir.join("bin/java"))?, b"bin/java");
    Ok(())
}

#[test]
fn valid_legacy_installation_needs_no_archive_or_receipt() -> Result<()> {
    let temp = tempdir()?;
    let cache = temp.path().canonicalize()?;
    let dir = cache.join("jdk");
    let pins = fixture(&dir)?;
    let receipt = cache.join(".jdk-fixture.verified-v1");
    assert!(pins.matches(&dir, None)?);
    assert!(!receipt.exists());
    std::thread::scope(|scope| {
        let jobs = (0..6)
            .map(|_| scope.spawn(|| pins.matches(&dir, Some(&cache))))
            .collect::<Vec<_>>();
        for job in jobs {
            assert!(job.join().unwrap().unwrap());
        }
    });
    let initial = receipt.metadata()?;
    assert_eq!(fs::read_to_string(&receipt)?, pins.stamp(&dir)?);
    assert!(pins.matches(&dir, Some(&cache))?);
    assert_eq!(receipt.metadata()?.ino(), initial.ino());
    assert!(!dir.join(".jdk-fixture.verified-v1").exists());
    Ok(())
}

#[test]
fn replacements_with_restored_mtime_fail_closed() -> Result<()> {
    let temp = tempdir()?;
    let cache = temp.path().canonicalize()?;
    let dir = cache.join("jdk");
    let pins = fixture(&dir)?;
    for name in pins.inputs.keys() {
        assert!(pins.matches(&dir, Some(&cache))?);
        let file = dir.join(name);
        let prior = file.metadata()?;
        let tmp = cache.join("replacement");
        fs::write(&tmp, vec![b'x'; name.len()])?;
        fs::set_permissions(&tmp, prior.permissions())?;
        fs::File::open(&tmp)?.set_modified(prior.modified()?)?;
        fs::rename(&tmp, &file)?;
        assert!(!pins.matches(&dir, Some(&cache))?, "{name}");
        fs::write(file, name)?;
    }
    let bad = dir.join("bin/javac");
    fs::set_permissions(&bad, fs::Permissions::from_mode(0o644))?;
    assert!(!pins.matches(&dir, Some(&cache))?);
    fs::remove_file(&bad)?;
    symlink(dir.join("bin/java"), bad)?;
    assert!(!pins.matches(&dir, Some(&cache))?);
    Ok(())
}

#[test]
fn cache_verification_never_uses_or_modifies_a_stamp() -> Result<()> {
    let temp = tempdir()?;
    let cache = temp.path().canonicalize()?;
    let dir = cache.join("jdk");
    let pins = fixture(&dir)?;
    let receipt = cache.join(".jdk-fixture.verified-v1");
    fs::write(dir.join("lib/modules"), b"different")?;
    let forged = pins.stamp(&dir)?;
    fs::write(&receipt, &forged)?;
    assert!(!pins.matches(&dir, None)?);
    assert_eq!(fs::read_to_string(&receipt)?, forged);
    let other = cache.join("other");
    fs::rename(&receipt, &other)?;
    symlink(&other, &receipt)?;
    assert!(!pins.matches(&dir, Some(&cache))?);
    fs::write(dir.join("lib/modules"), "lib/modules")?;
    assert!(pins.matches(&dir, Some(&cache))?);
    assert!(receipt.is_symlink());
    assert_eq!(fs::read_to_string(other)?, forged);
    Ok(())
}

#[test]
fn receipt_reuse_rechecks_identity_after_launchers() -> Result<()> {
    let temp = tempdir()?;
    let cache = temp.path().canonicalize()?;
    let dir = cache.join("jdk");
    let pins = fixture(&dir)?;
    assert!(pins.matches(&dir, Some(&cache))?);
    let receipt = cache.join(".jdk-fixture.verified-v1");
    let initial = fs::read(&receipt)?;
    let error = pins
        .check(&dir, Some(&cache), |path| {
            assert!(path.starts_with(dir.join("bin")));
            if path.ends_with("javac") {
                fs::write(dir.join("lib/modules"), "replaced")?;
            }
            file_hash(path)
        })
        .unwrap_err();
    assert!(error.to_string().contains("changed during verification"));
    assert_eq!(fs::read(&receipt)?, initial);
    assert!(!pins.matches(&dir, Some(&cache))?);
    Ok(())
}
