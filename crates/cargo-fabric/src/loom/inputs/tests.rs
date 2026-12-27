use super::*;
use std::{fs::File, io::Write};
use tempfile::tempdir;
use zip::{ZipWriter, write::SimpleFileOptions};

#[test]
#[ignore = "recomputes normalized pins from resolved input files"]
fn checked_loom_hashes() -> Result<()> {
    let path = std::env::var_os("RUST_FABRIC_BINDING_INPUTS")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("../../target/fabric/bindings/inputs.json"));
    let from: BindingInputs = serde_json::from_slice(&fs::read(path)?)?;
    let dir = tempdir()?;
    let pins = Pins::current()?;
    let verify = |p: &Archive, input: &Path, name: &str| -> Result<bool> {
        let out = dir.path().join(name);
        p.normalize(input, &out)?;
        let hash = file_hash(&out)?;
        println!("{name} {hash}");
        Ok(hash == p.digest)
    };
    let a = verify(&pins.game, &from.game, "game")?;
    let b = verify(&pins.game_sources, &from.game_sources, "game_sources")?;
    ensure!(a && b, "binding archive hash mismatch");
    Ok(())
}

fn archive(path: &Path, reverse: bool) -> Result<()> {
    let mut out = ZipWriter::new(File::create(path)?);
    let mut names = ["a.class", "b.class"];
    if reverse {
        names.reverse();
    }
    for name in names {
        out.start_file(name, SimpleFileOptions::default())?;
        out.write_all(&[name.as_bytes()[0]; 512])?;
    }
    out.finish()?;
    Ok(())
}

#[test]
fn normalized_digest_is_independent_of_order_and_checks_bounds() -> Result<()> {
    let temp = tempdir()?;
    let root = temp.path();
    let mut pin = Archive {
        files: 2,
        expanded: 1024,
        digest: String::new(),
    };
    let src = root.join("input");
    let one = root.join("one");
    let two = root.join("two");
    archive(&src, false)?;
    pin.normalize(&src, &one)?;
    archive(&src, true)?;
    pin.normalize(&src, &two)?;
    assert_eq!(fs::read(&one)?, fs::read(&two)?);
    pin.files += 1;
    assert!(pin.normalize(&src, &one).is_err());
    pin.files -= 1;
    pin.expanded -= 1;
    assert!(pin.normalize(&src, &one).is_err());
    Ok(())
}

// Emulate the data descriptors emitted by Gradle's Java ZIP writer.
fn streamed(path: &Path) -> Result<()> {
    let mut writer = ZipWriter::new_stream(File::create(path)?);
    for name in ["b.class", "a.class"] {
        writer.start_file(name, SimpleFileOptions::default())?;
        writer.write_all(&[name.as_bytes()[0]; 512])?;
    }
    writer.finish()?;
    assert!(
        zip::ZipArchive::new(File::open(path)?)?
            .decompressed_size()
            .is_none()
    );
    Ok(())
}

fn example(root: &Path) -> Result<(Pins, PathBuf)> {
    let src = root.join("gradle");
    fs::create_dir(&src)?;
    let canonical = src.join("canonical.jar");
    let game = src.join("game.jar");
    streamed(&game)?;
    let mut game_pin = Archive {
        digest: String::new(),
        expanded: 1024,
        files: 2,
    };
    game_pin.normalize(&game, &canonical)?;
    let digest = file_hash(&canonical)?;
    game_pin.digest = digest.clone();
    let pins = Pins {
        game: game_pin,
        game_sources: Archive {
            digest,
            expanded: 1024,
            files: 2,
        },
        modules: BTreeMap::from([(
            "events".into(),
            Artifacts {
                version: "1.0".into(),
                classes: file_hash(&game)?,
                sources: file_hash(&canonical)?,
            },
        )]),
    };
    let paths = pins.paths(&src);
    for to in [&paths.game, &paths.modules["events"].classes] {
        fs::copy(&game, to)?;
    }
    for to in [&paths.game_sources, &paths.modules["events"].sources] {
        fs::copy(&canonical, to)?;
    }
    let resolved = src.join("inputs.json");
    fs::write(&resolved, serde_json::to_vec(&paths)?)?;
    Ok((pins, resolved))
}

#[test]
fn coverage_needs_only_the_pinned_merged_game_from_the_binding_cache() -> Result<()> {
    let tmp = tempdir()?;
    let root = tmp.path().join(key());
    let mut pins = Pins::current()?;
    let game = pins.paths(&root).game;
    assert!(pins.cached_game(&root)?.is_none());
    assert!(!root.exists());
    fs::create_dir(&root)?;

    let bytes = b"merged";
    pins.game.digest = digest(bytes);
    fs::write(&game, bytes)?;
    for _ in 0..2 {
        assert_eq!(pins.cached_game(&root)?.as_ref(), Some(&game));
    }
    // The full generator and cache verification still require every pair.
    assert!(!pins.valid(&root)?);
    let modified = game.metadata()?.modified()?;
    fs::write(&game, b"broken")?;
    File::open(&game)?.set_modified(modified)?;
    assert!(pins.cached_game(&root)?.is_none());
    fs::remove_file(&game)?;
    assert!(pins.cached_game(&root)?.is_none());

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let external = tmp.path().join("another.jar");
        fs::write(&external, bytes)?;
        symlink(&external, &game)?;
        assert!(pins.cached_game(&root)?.is_none());
        let alias = tmp.path().join("alias");
        symlink(&root, &alias)?;
        assert!(pins.cached_game(&alias).is_err());
    }
    Ok(())
}

#[test]
fn independent_worktrees_resolve_once_and_reuse_offline() -> Result<()> {
    use std::{
        sync::{
            Barrier,
            atomic::{AtomicUsize, Ordering},
        },
        thread,
    };
    let tmp = tempdir()?;
    let (pins, raw) = example(tmp.path())?;
    let home = tmp.path().join("cache");
    let gate = Barrier::new(6);
    let calls = AtomicUsize::new(0);
    thread::scope(|threads| -> Result<()> {
        let mut launches = Vec::new();
        for i in 0..6 {
            let launch = |index: usize| -> Result<()> {
                let json = tmp.path().join(index.to_string()).join("inputs.json");
                gate.wait();
                let result = assemble(&pins, &home, &json, |_| {
                    calls.fetch_add(1, Ordering::SeqCst);
                    Ok(raw.clone())
                })?;
                assert_eq!(result.game, pins.paths(&home.join(key())).game);
                assert_eq!(fs::read(json)?, serde_json::to_vec(&result)?);
                Ok(())
            };
            launches.push(threads.spawn(move || launch(i)));
        }
        for handle in launches {
            handle.join().expect("worker panicked")?;
        }
        Ok(())
    })?;
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let json = tmp.path().join("0/inputs.json");
    let timestamp = fs::metadata(&json)?.modified()?;
    fs::remove_dir_all(raw.parent().unwrap())?;
    assemble(&pins, &home, &json, |_| {
        panic!("unexpected Gradle invocation")
    })?;
    assert_eq!(fs::metadata(&json)?.modified()?, timestamp);
    Ok(())
}

#[test]
fn migrate_then_recover_corruption_without_publishing_a_partial_set() -> Result<()> {
    let tmp = tempdir()?;
    let (pins, raw) = example(tmp.path())?;
    let home = tmp.path().join("cache");
    let json = tmp.path().join("project.json");
    fs::copy(&raw, &json)?;
    let first = assemble(&pins, &home, &json, |_| panic!("valid existing inputs"))?;
    let published = fs::read(&json)?;
    fs::write(&first.modules["events"].classes, b"broken")?;
    let wrong = tmp.path().join("wrong.json");
    let mut untrusted: BindingInputs = serde_json::from_slice(&fs::read(&raw)?)?;
    untrusted.modules.clear();
    fs::write(&wrong, serde_json::to_vec(&untrusted)?)?;
    assert!(assemble(&pins, &home, &json, |_| Ok(wrong)).is_err());
    assert!(!pins.valid(&home.join(key()))?);
    assert_eq!(fs::read(&json)?, published);
    let second = assemble(&pins, &home, &json, |_| Ok(raw.clone()))?;
    assert_eq!(first.game, second.game);
    assert!(pins.valid(&home.join(key()))?);
    // No path to the repair source remains in the worktree or shared manifest.
    assert_eq!(fs::read(&json)?, published);
    Ok(())
}

#[cfg(unix)]
#[test]
fn reject_linked_resolver_and_cache_inputs() -> Result<()> {
    use std::os::unix::fs::symlink;
    let tmp = tempdir()?;
    let (pins, raw) = example(tmp.path())?;
    let home = tmp.path().join("cache");
    let json = tmp.path().join("project.json");
    let linked = tmp.path().join("linked.json");
    symlink(&raw, &linked)?;
    assert!(assemble(&pins, &home, &json, |_| Ok(linked)).is_err());
    assert!(!home.join(key()).exists());
    assert!(!json.exists());
    symlink(tmp.path().join("absent"), home.join(key()))?;
    assert!(verify(&home).is_err());
    assert!(assemble(&pins, &home, &json, |_| unreachable!()).is_err());
    Ok(())
}
