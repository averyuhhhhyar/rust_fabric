use super::*;
use crate::native::PLATFORMS;
use std::io::Write;
use zip::{ZipWriter, write::SimpleFileOptions};

#[test]
fn reject_case_variant_manifest_resource() -> Result<()> {
    let root = tempfile::tempdir()?;
    let dir = root.path().join("meta-inf");
    fs::create_dir(&dir)?;
    fs::write(dir.join("Manifest.mf"), b"Main-Class: bad.Launcher\r\n")?;
    let mut files = BTreeMap::new();
    let error = resources(root.path(), root.path(), &mut files).unwrap_err();
    assert!(error.to_string().contains("reserved resource"));
    assert!(files.is_empty());
    Ok(())
}

/// Rebuild a valid ZIP so a bad CRC cannot be mistaken for a successful
/// metadata, platform or native digest check.
fn change_entry(source: &Path, dest: &Path, entry: &str, replace: Option<&[u8]>) -> Result<()> {
    let mut reader = ZipArchive::new(fs::File::open(source)?)?;
    let mut writer = ZipWriter::new(fs::File::create(dest)?);
    let mut found = false;
    for index in 0..reader.len() {
        let file = reader.by_index(index)?;
        if file.name()? == entry {
            found = true;
            if let Some(bytes) = replace {
                writer.start_file(entry, SimpleFileOptions::default())?;
                writer.write_all(bytes)?;
            }
        } else {
            writer.raw_copy_file(file)?;
        }
    }
    ensure!(found, "missing test entry {entry}");
    writer.finish()?;
    Ok(())
}

#[test]
#[ignore = "builds the four release libraries and uses the managed JDK"]
fn checked_distribution() -> Result<()> {
    let tools = Tools::new(false)?;
    let mut project = Project::find(Some("hello-world"), None)?;
    let libs = PLATFORMS
        .iter()
        .map(|target| project.build(&tools, target, true, false))
        .collect::<Result<Vec<_>>>()?;
    let tmp = tempfile::tempdir()?;
    project.target = tmp.path().to_path_buf();
    let jar = package(&tools, &project, &libs, "")?;
    verify(&tools, &project, &jar)?;
    let first = digest(&fs::read(&jar)?);
    let report: serde_json::Value =
        serde_json::from_slice(&fs::read(jar.with_extension("bindings.json"))?)?;
    assert_eq!(
        report["compilation"],
        serde_json::json!({"profile":"release", "native_cpu":false})
    );
    let repeated = package(&tools, &project, &libs, "")?;
    assert_eq!(first, digest(&fs::read(repeated)?));

    let other = Project::find(Some("lifecycle-fixture"), None)?;
    assert!(
        inspect(&other, &jar)
            .unwrap_err()
            .to_string()
            .contains("belongs to")
    );

    let bad = tmp.path().join("edited.jar");
    let rejected = |name: &str, bytes: Option<&[u8]>, reason: &str| -> Result<()> {
        change_entry(&jar, &bad, name, bytes)?;
        let error = inspect(&project, &bad).unwrap_err().to_string();
        ensure!(error.contains(reason), "expected {reason}, got {error}");
        Ok(())
    };
    let m = &libs[0].metadata;
    let prefix = m.namespace.replace('.', "/");
    let bridge = format!("{prefix}/NativeBridge.class");
    let mut class = Vec::new();
    ZipArchive::new(fs::File::open(&jar)?)?
        .by_name(&bridge)?
        .read_to_end(&mut class)?;
    let plan = m.selection()?.plan()?;
    let dispatch = dispatch_descriptor(&plan);
    let corrupt = |original: &[u8], key: &[u8], replacement: u8| -> Result<Vec<u8>> {
        let mut altered = original.to_vec();
        let start = altered
            .windows(key.len())
            .position(|s| s == key)
            .with_context(|| format!("missing constant {:?}", String::from_utf8_lossy(key)))?;
        altered[start + key.len() - 1] = replacement;
        Ok(altered)
    };
    let bad_signature = corrupt(&class, dispatch.as_bytes(), b'J')?;
    rejected(
        &bridge,
        Some(&bad_signature),
        "wrong Java signature for dispatch",
    )?;
    let missing_count = corrupt(&class, b"dispatchCounts", b'X')?;
    rejected(
        &bridge,
        Some(&missing_count),
        "missing Java method dispatchCounts",
    )?;
    let missing_groups = corrupt(&class, b"dispatchGroups", b'X')?;
    rejected(
        &bridge,
        Some(&missing_groups),
        "missing Java method dispatchGroups",
    )?;
    let event = plan
        .events
        .iter()
        .find(|event| event.name == "END_CLIENT_TICK")
        .context("missing inventory event")?;
    ensure!(
        plan.filters.contains_key(&event.id),
        "inventory filtering was not selected"
    );
    let tick = format!("{prefix}/NativeBridge$ClientAdapters$Tick{}", event.id);
    let adapter = format!("{tick}.class");
    let mut bytes = Vec::new();
    ZipArchive::new(fs::File::open(&jar)?)?
        .by_name(&adapter)?
        .read_to_end(&mut bytes)?;
    let altered = corrupt(&bytes, b"\0\x06accept", b'X')?;
    rejected(&adapter, Some(&altered), "incorrect tick adapter")?;
    rejected(&adapter, Some(&class), "wrong event helper class")?;
    rejected(
        &format!("{tick}$Scratch.class"),
        None,
        "missing event helper",
    )?;
    rejected(
        &format!("{prefix}/NativeBridge$Registrations.class"),
        None,
        "missing event helper",
    )?;
    rejected(
        &format!("{prefix}/NativeBridge$ClientAdapters.class"),
        None,
        "missing helper",
    )?;
    rejected(
        &format!("{prefix}/NativeBridge$Snapshots.class"),
        None,
        "missing helper",
    )?;
    rejected(
        &format!("{prefix}/{}Client.class", m.class),
        None,
        "initializer",
    )?;
    rejected("fabric.mod.json", Some(b"{}"), "fabric.mod.json")?;
    rejected(manifest::PATH, None, "missing JAR manifest")?;
    rejected(
        manifest::PATH,
        Some(b"Manifest-Version: 1.0\r\nMain-Class: bad.Launcher\r\n\r\n"),
        "JAR manifest disagrees",
    )?;
    for lib in &libs {
        let name = format!("natives/{}/{}", lib.platform, lib.filename());
        let reason = if lib.platform == platform() {
            "missing host binary"
        } else {
            "resource list"
        };
        rejected(&name, None, reason)?;
        let mut changed = lib.bytes.clone();
        changed.extend_from_slice(b"changed");
        rejected(&name, Some(&changed), "digest mismatch")?;
        if lib.platform != libs[0].platform {
            rejected(&name, Some(&libs[0].bytes), "binary format")?;
        }
    }
    Ok(())
}

/// Verify the scoped event ABI, then remove its class or invalidate a method
/// without corrupting the ZIP. These must fail before any native code runs.
pub(crate) fn check_session_archive(project: &Project, jar: &Path) -> Result<()> {
    let namespace = inspect(project, jar)?;
    let name = format!("{}/NativeBridge$Session.class", namespace.replace('.', "/"));
    let work = tempfile::tempdir_in(&project.target)?;
    let bad = work.path().join("bad-session.jar");
    change_entry(jar, &bad, &name, None)?;
    let error = inspect(project, &bad).unwrap_err();
    ensure!(format!("{error:#}").contains("missing event helper"));
    let mut bytes = Vec::new();
    ZipArchive::new(fs::File::open(jar)?)?
        .by_name(&name)?
        .read_to_end(&mut bytes)?;
    let offset = bytes
        .windows(8)
        .position(|v| v == b"\0\x06retire")
        .context("missing session retirement method")?;
    bytes[offset + 7] = b'X';
    change_entry(jar, &bad, &name, Some(&bytes))?;
    let error = inspect(project, &bad).unwrap_err();
    ensure!(format!("{error:#}").contains("incorrect session adapter"));
    Ok(())
}
