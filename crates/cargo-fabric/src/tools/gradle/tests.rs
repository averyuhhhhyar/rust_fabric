use super::*;
use crate::tools::digest;
use std::fs;
use tempfile::tempdir;

fn fixture(home: &Path, pins: &mut Inputs) -> Result<()> {
    for (name, hash) in &mut pins.inputs {
        let path = home.join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(&path, name.as_bytes())?;
        *hash = digest(name.as_bytes());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(home.join("bin/gradle"), fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

#[test]
fn archive_version_and_selected_files_must_agree() -> Result<()> {
    let temp = tempdir()?;
    let mut tools = Tools::in_directory(temp.path(), true)?;
    let mut pins = Inputs::pinned(&tools)?;
    assert!(!pins.complete("other"));
    pins.inputs.remove("bin/gradle");
    assert!(!pins.complete(versions()["gradle"]));
    tools.manifest.gradle.1.clear();
    assert!(verify(&tools).is_err());
    tools.manifest.gradle.1 = "0".repeat(64);
    assert!(Inputs::pinned(&tools).is_err());
    Ok(())
}

#[test]
fn every_launch_input_is_checked_without_a_download() -> Result<()> {
    let temp = tempdir()?;
    let tools = Tools::in_directory(temp.path(), true)?;
    let mut pins = Inputs::pinned(&tools)?;
    let home = tools.root.join(format!("gradle-{}", &pins.archive[..16]));
    assert!(!verify(&tools)?);
    fixture(&home, &mut pins)?;
    assert!(pins.matches(&home)?);
    for name in pins.inputs.keys() {
        let path = home.join(name);
        let modified = path.metadata()?.modified()?;
        fs::write(&path, vec![b'x'; name.len()])?;
        fs::File::options()
            .write(true)
            .open(&path)?
            .set_modified(modified)?;
        assert!(!pins.matches(&home)?, "{name}");
        fs::write(&path, name.as_bytes())?;
        assert!(pins.matches(&home)?);
    }
    // The real API must reject the nonempty fixtures. cache verify is
    // read-only and an offline repair cannot replace them without the ZIP.
    assert!(verify(&tools).is_err());
    assert!(!tools.root.join("downloads").exists());
    assert!(tools.gradle_home().is_err());
    assert!(pins.matches(&home)?);
    Ok(())
}

#[cfg(unix)]
#[test]
fn require_executable_regular_shell() -> Result<()> {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let temp = tempdir()?;
    let root = temp.path().canonicalize()?;
    let tools = Tools::in_directory(&root, true)?;
    let mut pins = Inputs::pinned(&tools)?;
    fixture(&root, &mut pins)?;
    let shell = root.join("bin/gradle");
    fs::set_permissions(&shell, fs::Permissions::from_mode(0o644))?;
    assert!(!pins.matches(&root)?);
    fs::set_permissions(&shell, fs::Permissions::from_mode(0o755))?;
    fs::rename(&shell, root.join("script"))?;
    symlink("../script", &shell)?;
    assert!(!pins.matches(&root)?);
    Ok(())
}
