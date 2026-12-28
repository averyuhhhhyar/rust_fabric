use super::*;
use crate::{native::PLATFORMS, tools::digest};
use std::io::Write;
use zip::{ZipWriter, write::SimpleFileOptions};

#[test]
fn client_play_never_leaks_into_plain_server_traffic() -> Result<()> {
    use fabric_codegen::usage::{Mode, Selection};
    for (mode, key, client) in [
        (Mode::Full, "server.play", false),
        (Mode::Selected, "server.play", false),
        (Mode::Selected, "client.play", true),
        (
            Mode::Selected,
            "event.ClientTickEvents.END_CLIENT_TICK",
            false,
        ),
    ] {
        let plan = Selection::new(mode, [key.to_owned()].into()).plan()?;
        let source = server_callbacks(&plan);
        assert_eq!(source.contains("registerClientPlay("), client);
        assert_eq!(source.contains("registerPlayCodecs("), client);
        assert_eq!(source.contains("sendClientPlay("), client);
        assert!(!source.contains("net.minecraft.client."));
    }
    Ok(())
}

#[test]
fn server_event_replies_keep_the_package_dispatch_signatures() -> Result<()> {
    use fabric_codegen::usage::{Mode, Selection};
    for service in ["server.commands", "server.play"] {
        for (listener, revisions) in [
            ("filter.38.player.snapshot_8", false),
            ("filter.38.player.session_pending_8", false),
            ("filter.109.server.main", true),
        ] {
            let plan = Selection::new(
                Mode::Selected,
                [service.to_owned(), listener.to_owned()].into(),
            )
            .plan()?;
            let source = server_callbacks(&plan);
            let commands = service == "server.commands";
            assert_eq!(source.contains("int commandDispatch("), commands);
            assert_eq!(source.contains("void playDispatch("), !commands);
            assert_eq!(
                source.contains("native long commandDispatchWithEvents("),
                commands && revisions
            );
            assert_eq!(
                source.contains("native int playDispatchWithEvents("),
                !commands && revisions
            );
            assert_eq!(source.contains("recoverSubscriptions(failure)"), revisions);
            assert_eq!(source.contains("install(revision)"), revisions);
            assert_eq!(
                source.contains("native int commandDispatch("),
                commands && !revisions
            );
            assert_eq!(
                source.contains("native void playDispatch("),
                !commands && !revisions
            );
        }
    }
    Ok(())
}

#[test]
fn snapshots_preserve_names_and_isolate_replacements() -> Result<()> {
    let external = tempfile::tempdir()?;
    let target = tempfile::tempdir()?;
    let jar = external.path().join("mod v1-dev.jar");
    fs::write(&jar, b"first")?;
    let (one, first) = snapshot_jar(target.path(), &jar)?;
    assert_eq!(first.file_name(), jar.file_name());
    assert_eq!(first.parent(), Some(one.path()));
    fs::write(&jar, b"other")?;
    let (two, second) = snapshot_jar(target.path(), &jar)?;
    fs::remove_file(&jar)?;
    fs::write(&jar, b"third")?;
    assert_eq!(fs::read(&first)?, b"first");
    assert_eq!(fs::read(&second)?, b"other");
    assert!(!external.path().join(".locks").try_exists()?);
    one.close()?;
    assert!(!first.try_exists()?);
    assert!(second.is_file());
    two.close()?;
    assert!(!second.try_exists()?);
    assert_eq!(fs::read(&jar)?, b"third");
    assert!(snapshot_jar(target.path(), external.path()).is_err());
    assert_eq!(fs::read_dir(target.path())?.count(), 0);
    Ok(())
}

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

#[test]
fn native_directories_cannot_hide_files_or_links() -> Result<()> {
    let mut zip = ZipWriter::new(tempfile::tempfile()?);
    let options = SimpleFileOptions::default().system(zip::System::Unix);
    zip.add_directory("natives/", options)?;
    zip.start_file("natives/linux-x86_64/", options)?;
    zip.start_file("META-INF/rust-fabric/", options.external_attributes(0))?;
    zip.write_all(b"data")?;
    zip.add_symlink("META-INF/rust-fabric/example/", "target", options)?;
    zip.start_file("META-INF/rust-fabric/example/linux-x86_64.sha256", options)?;
    zip.start_file(
        "META-INF/rust-fabric/valid/",
        options.external_attributes(0),
    )?;
    let mut jar = ZipArchive::new(zip.finish()?)?;
    assert!(natives::is_resource_directory(&mut jar.by_index(0)?)?);
    for index in 1..=3 {
        assert!(natives::is_resource_directory(&mut jar.by_index(index)?).is_err());
    }
    assert!(!natives::is_resource_directory(&mut jar.by_index(4)?)?);
    assert!(natives::is_resource_directory(&mut jar.by_index(5)?)?);
    Ok(())
}

#[test]
fn vulkan_lookups_preserve_the_full_mod_namespace() -> Result<()> {
    for (group, id, prefix) in [
        ("dev.example", "demo", "dev_example_demo"),
        ("dev.example", "initialize", "dev_example_initialize"),
        (
            "dev.ex_mod.initialize",
            "initialize",
            "dev_ex_1mod_initialize_initialize",
        ),
    ] {
        let namespace = format!("{group}.{id}");
        let mut m: Mod = serde_json::from_value(json!({
            "package": "demo", "id": id, "class": "Demo", "namespace": namespace,
            "symbol": format!("rustfabric_{prefix}_initialize")
        }))?;
        m.vulkan = true;
        let expected = format!("rustfabric_{prefix}_vulkan_v4");
        assert_eq!(m.vulkan_symbol(), expected);

        let root = tempfile::tempdir()?;
        let mut compiler = std::process::Command::new("javac");
        hooks::compile(&m, root.path(), &mut compiler, &[])?;
        let package = root.path().join(namespace.replace('.', "/"));
        let source = fs::read_to_string(package.join("VulkanBridge.java"))?;
        assert!(source.contains(&format!(r#"link("{expected}","#)));
        assert!(source.contains(&format!(r#"link("{expected}_device","#)));
    }
    Ok(())
}

#[test]
fn graphics_mixins_share_the_escaped_id_and_keep_raw_translation_keys() -> Result<()> {
    use fabric_codegen::usage::{Mode, Selection};

    let plan = Selection::new(Mode::Selected, BTreeSet::new()).plan()?;
    for (id, unique) in [
        ("ice-ray", "ice_0ray"),
        ("ice_ray", "ice_1ray"),
        ("ice_0ray", "ice_10ray"),
    ] {
        let namespace = format!("dev.example.{unique}");
        let mut m: Mod = serde_json::from_value(json!({
            "package": "sample", "id": id, "class": "Sample", "namespace": namespace,
            "symbol": "rustfabric_test_initialize"
        }))?;
        m.client.startup = true;
        m.client.options = true;
        m.client.sections = true;
        m.client.light = true;
        m.client.neighborhood = true;
        m.vulkan = true;
        m.ray_query = true;
        m.world = true;
        m.prepare = true;
        m.post = true;

        // Render the actual selected classes. Creating a Command only records
        // source arguments and does not require a system JDK.
        let root = tempfile::tempdir()?;
        let mut compiler = std::process::Command::new("javac");
        hooks::compile(&m, root.path(), &mut compiler, &[])?;
        client::compile(&m, &plan, root.path(), &mut compiler)?;
        let mut checked = BTreeSet::new();
        for argument in compiler.get_args() {
            let path = Path::new(argument);
            if path.extension().is_none_or(|extension| extension != "java") {
                continue;
            }
            let source = fs::read_to_string(path)?;
            for token in [
                "@PACKAGE@",
                "@ID@",
                "@UNIQUE@",
                "@FEATURES@",
                "@SYMBOL@",
                "// @if ",
                "// @end",
            ] {
                assert!(!source.contains(token), "left {token} in {path:?}");
            }
            let name = path.file_stem().unwrap().to_str().unwrap();
            if matches!(name, "VulkanAccess" | "VulkanBridge" | "ClientLifecycle") {
                assert!(
                    source.contains(&format!("rf${unique}$")),
                    "{name} in {namespace}"
                );
                checked.insert(name.to_owned());
            }
            if name == "Startup" {
                assert!(source.contains(&format!("{id}.continue")));
                checked.insert(name.to_owned());
            }
        }
        assert_eq!(checked.len(), 4);
    }
    Ok(())
}

#[test]
fn declared_java_entrypoints_can_use_inactive_initializer_names() -> Result<()> {
    let mut m: Mod = serde_json::from_value(json!({
        "package":"foo", "id":"foo", "class":"Foo", "namespace":"dev.example.foo",
        "symbol":"rustfabric_dev_example_foo_initialize"
    }))?;
    m.flags = 2;
    let prefix = "dev/example/foo";
    let mut zip = ZipWriter::new(tempfile::tempfile()?);
    for file in [
        "dev/example/foo/FooMain.class",
        "example/Outer$Adapter.class",
    ] {
        zip.start_file(file, SimpleFileOptions::default())?;
    }
    let archive = ZipArchive::new(zip.finish()?)?;
    let mut settings = json!({"java-entrypoints": {
        "main":["dev.example.foo.FooMain"],
        "custom":["example.Outer$Adapter"]
    }});
    check_authored_entrypoints(&archive, &m, prefix, &settings)?;
    settings["java-entrypoints"]["custom"] = json!(["example.Outer$Missing"]);
    let err = check_authored_entrypoints(&archive, &m, prefix, &settings).unwrap_err();
    assert!(
        err.to_string()
            .contains("missing Java entrypoint example.Outer$Missing")
    );
    let err = check_authored_entrypoints(&archive, &m, prefix, &Value::Null).unwrap_err();
    assert!(
        err.to_string()
            .contains("unexpected Fabric initializer dev/example/foo/FooMain.class")
    );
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
    check_distribution(&PLATFORMS, "")
}

#[test]
#[ignore = "builds one release library and uses the managed JDK"]
fn checked_host_distribution() -> Result<()> {
    let host = platform();
    check_distribution(&[&host], &format!("-{host}"))
}

fn check_distribution(platforms: &[&str], suffix: &str) -> Result<()> {
    let tools = Tools::new(false)?;
    let mut project = Project::find(Some("hello-world"), None)?;
    let mut libs = project.build_targets(&tools, platforms, true, false)?;
    let tmp = tempdir_in(&project.target)?;
    project.target = tmp.path().to_path_buf();
    let jar = package(&tools, &project, &libs, suffix)?;
    let warm = verify_in_scratch(&tools, &project, &jar)?;
    let first = digest(&fs::read(&jar)?);
    let report: serde_json::Value =
        serde_json::from_slice(&fs::read(jar.with_extension("bindings.json"))?)?;
    assert_eq!(report["platforms"], serde_json::json!(platforms));
    assert_eq!(
        report["compilation"],
        serde_json::json!({"profile":"release", "native_cpu":false})
    );
    let repeated = package(&tools, &project, &libs, suffix)?;
    assert_eq!(first, digest(&fs::read(repeated)?));

    let other = Project::find(Some("lifecycle-fixture"), None)?;
    assert!(
        inspect(&other, &jar)
            .unwrap_err()
            .to_string()
            .contains("belongs to")
    );

    // Preserve the packaged bytes, changing only explicit parent records.
    let repacked = tmp.path().join("repacked.jar");
    fs::copy(&jar, &repacked)?;
    let append = || fs::File::options().read(true).write(true).open(&repacked);
    let mut writer = ZipWriter::new_append(append()?)?;
    let options = SimpleFileOptions::default();
    writer.add_directory("natives/", options)?;
    for platform in platforms {
        writer.add_directory(format!("natives/{platform}/"), options)?;
    }
    writer.add_directory("META-INF/rust-fabric/", options.external_attributes(0))?;
    writer.add_directory(
        format!("META-INF/rust-fabric/{}/", libs[0].metadata.id),
        options,
    )?;
    writer.finish()?;
    assert_eq!(inspect(&project, &repacked)?, libs[0].metadata.namespace);
    let mut writer = ZipWriter::new_append(append()?)?;
    writer.add_directory("natives/unrelated/", options)?;
    writer.finish()?;
    let reason = inspect(&project, &repacked).unwrap_err();
    assert!(
        reason
            .to_string()
            .contains("unexpected native resource directory"),
        "{reason}"
    );

    // An authored directory colliding with a generated file can have
    // valid ZIP headers, CRCs, metadata and bytecode.
    fs::copy(&jar, &repacked)?;
    let mut writer = ZipWriter::new_append(append()?)?;
    writer.add_directory("resourcepacks/sample/", options)?;
    writer.start_file("resourcepacks/sample/pack.mcmeta", options)?;
    writer.write_all(b"{}")?;
    writer.finish()?;
    assert_eq!(inspect(&project, &repacked)?, libs[0].metadata.namespace);
    let mut writer = ZipWriter::new_append(append()?)?;
    writer.start_file("resourcepacks/sample/pack.mcmeta/extra", options)?;
    writer.finish()?;
    let reason = inspect(&project, &repacked).unwrap_err().to_string();
    assert!(
        reason.contains("JAR file resourcepacks/sample/pack.mcmeta is also a directory"),
        "{reason}"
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
    let initializer = format!("{prefix}/{}Client.class", m.class);
    rejected(&initializer, None, "initializer")?;
    rejected(
        &initializer,
        Some(&class),
        "expected public Fabric initializer",
    )?;
    let mut client = Vec::new();
    ZipArchive::new(fs::File::open(&jar)?)?
        .by_name(&initializer)?
        .read_to_end(&mut client)?;
    let wrong_interface = corrupt(&client, b"net/fabricmc/api/ClientModInitializer", b'X')?;
    rejected(
        &initializer,
        Some(&wrong_interface),
        "implementing net.fabricmc.api.ClientModInitializer",
    )?;
    let wrong_callback = corrupt(&client, b"onInitializeClient", b'X')?;
    rejected(
        &initializer,
        Some(&wrong_callback),
        ".onInitializeClient()V",
    )?;
    let missing_initialize = corrupt(&class, b"\0\x0ainitialize", b'X')?;
    rejected(
        &bridge,
        Some(&missing_initialize),
        "missing Java method initialize",
    )?;
    rejected("fabric.mod.json", Some(b"{}"), "fabric.mod.json")?;
    rejected(manifest::PATH, None, "missing JAR manifest")?;
    rejected(
        manifest::PATH,
        Some(b"Manifest-Version: 1.0\r\nMain-Class: bad.Launcher\r\n\r\n"),
        "JAR manifest disagrees",
    )?;
    let host = libs.iter().find(|lib| lib.platform == platform()).unwrap();
    let pin = natives::checksum_path(host);
    let altered = corrupt(&class, pin.as_bytes(), b'X')?;
    rejected(&bridge, Some(&altered), "native checksum list")?;
    rejected(&pin, None, "native checksum resource count")?;
    for len in [0, 31, 32, 33] {
        rejected(&pin, Some(&vec![0; len]), "native digest mismatch")?;
    }
    // Invoke the loader directly, bypassing Rust inspection. The host's
    // extracted library is already cached, but the JAR must still supply a
    // well-formed digest before the cache can be consulted.
    let probe = warm.path().join("Verify.java");
    let cache = warm.path().join("natives");
    let hash = digest(&host.bytes);
    let loaded = cache
        .join(&host.metadata.id)
        .join(&hash)
        .join(host.filename());
    assert_eq!(crate::tools::file_hash(&loaded)?, hash);
    for (payload, expected) in [
        (None, "Missing native checksum"),
        (Some(&[0; 33][..]), "Invalid native checksum"),
        (Some(&[0; 32][..]), "Native digest mismatch"),
    ] {
        change_entry(&jar, &bad, &pin, payload)?;
        let result = tools
            .java("java")?
            .arg("--enable-native-access=ALL-UNNAMED")
            .arg(format!("-Drustfabric.cache={}", cache.display()))
            .arg("-cp")
            .arg(&bad)
            .arg(&probe)
            .arg(format!("{}.NativeBridge", m.namespace))
            .output()?;
        let error = String::from_utf8_lossy(&result.stderr);
        ensure!(
            !result.status.success() && error.contains(expected),
            "expected {expected}, got {error}"
        );
    }
    assert_eq!(crate::tools::file_hash(&loaded)?, hash);
    warm.close()?;
    assert!(!cache.try_exists()?);
    for lib in &libs {
        let name = format!("natives/{}/{}", lib.platform, lib.filename());
        let reason = if libs.len() == 1 {
            "no Rust Fabric native libraries"
        } else if lib.platform == platform() {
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
    // Appending data preserves ELF symbols and metadata. It can invalidate
    // a signed library. TODO: build a second valid native revision for
    // Windows and macOS host-only runs instead of editing a signed binary.
    let Some(linux) = libs.iter_mut().find(|lib| lib.platform == "linux-x86_64") else {
        return Ok(());
    };
    let old = tmp.path().join("original.jar");
    fs::copy(&jar, &old)?;
    let changed = [natives::checksum_path(linux), natives::library_path(linux)];
    linux.bytes.extend_from_slice(b"native-only revision");
    package(&tools, &project, &libs, suffix)?;
    let verified = verify(&tools, &project, &jar)?;
    assert_eq!(
        crate::tools::file_hash(verified.path())?,
        crate::tools::file_hash(&jar)?
    );
    let snapshot = verified.path().to_path_buf();
    verified.close()?;
    assert!(!snapshot.try_exists()?);
    assert!(!project.target.join("natives").try_exists()?);
    let next: Value = serde_json::from_slice(&fs::read(jar.with_extension("bindings.json"))?)?;
    assert_eq!(report["javac_sha256"], next["javac_sha256"]);
    assert_eq!(report["sources"], next["sources"]);
    assert_ne!(report["jar_sha256"], next["jar_sha256"]);
    assert_eq!(changed_raw_entries(&old, &jar)?, changed);
    let clean = package(&tools, &project, &libs, "-clean")?;
    assert_eq!(fs::read(clean)?, fs::read(jar)?);
    Ok(())
}

fn changed_raw_entries(old: &Path, new: &Path) -> Result<Vec<String>> {
    let mut old = ZipArchive::new(fs::File::open(old)?)?;
    let mut new = ZipArchive::new(fs::File::open(new)?)?;
    assert_eq!(old.len(), new.len());
    let mut changed = Vec::new();
    for i in 0..old.len() {
        let mut before = old.by_index_raw(i)?;
        let mut after = new.by_index_raw(i)?;
        assert_eq!(before.name()?, after.name()?);
        let mut a = Vec::new();
        let mut b = Vec::new();
        before.read_to_end(&mut a)?;
        after.read_to_end(&mut b)?;
        if a != b {
            changed.push(before.name()?.into_owned());
        }
    }
    Ok(changed)
}

// Rename one method or Panama symbol and rebuild the ZIP. The
// native binary, manifest and other classes remain from this exact build.
pub(crate) fn check_hook_archive(project: &Project, jar: &Path, m: &Mod) -> Result<()> {
    let prefix = inspect(project, jar)?.replace('.', "/");
    let work = tempfile::tempdir_in(&project.target)?;
    let bad = work.path().join("bad-hook.jar");
    let mut archive = ZipArchive::new(fs::File::open(jar)?)?;
    let mut renderer = Vec::new();
    archive
        .by_name("probe/RendererProbe.class")?
        .read_to_end(&mut renderer)?;
    let check = |symbol| hooks::lookup::renderer(&renderer, "probe/RendererProbe", symbol);
    check("current")?;
    // Both old symbols still appear in the constant pool, outside the calls.
    let error = check("old").unwrap_err();
    ensure!(
        error.to_string().contains("DEVICE for old_device"),
        "{error}"
    );

    let mut reject = |owner: &str, name: &str, signature: &str| -> Result<()> {
        let path = format!("{owner}.class");
        let mut bytes = Vec::new();
        archive.by_name(&path)?.read_to_end(&mut bytes)?;
        let mut key = u16::try_from(name.len())?.to_be_bytes().to_vec();
        key.extend_from_slice(name.as_bytes());
        let at = bytes
            .windows(key.len())
            .position(|s| s == key)
            .with_context(|| format!("missing {owner}.{name}"))?;
        bytes[at + key.len() - 1] = b'X';
        change_entry(jar, &bad, &path, Some(&bytes))?;
        let error = inspect(project, &bad).unwrap_err();
        let expected = format!("{owner}.{name}{signature}");
        ensure!(
            error.to_string().contains(&expected),
            "expected {expected}, got {error}"
        );
        Ok(())
    };
    for (function, signature) in [("sum", "(II)I"), ("product", "(II)J")] {
        let (id, hook) = m
            .hooks
            .iter()
            .find(|(_, hook)| hook.function == function)
            .with_context(|| format!("missing hook {function}"))?;
        let wrapper = format!("org/rustfabric/generated/H{id}");
        reject(&wrapper, "call", signature)?;
        if hook.panama() {
            reject(&wrapper, &format!("rustfabric_panama_{id}"), "")?;
        } else {
            reject(&wrapper, "invoke", "(Ljava/lang/Class;II)I")?;
        }
    }
    reject(&format!("{prefix}/NativeBridge"), "ensureLoaded", "()V")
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
