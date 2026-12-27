use crate::tools::{Tools, digest, versions};
use anyhow::Result;
use std::{fs, io::Write, path::Path};
use zip::{ZipWriter, write::SimpleFileOptions};

#[test]
fn offline_rejection_does_not_create_a_profile() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let profile = tmp.path().join("profile");
    assert!(super::prepare_game_directory(&profile, true).is_err());
    assert!(!profile.exists());
    super::prepare_game_directory(&profile, false)?;
    let log = profile.join("test.log");
    fs::write(&log, "earlier run")?;
    assert!(super::prepare_game_directory(&profile, true).is_err());
    assert_eq!(fs::read(&log)?, b"earlier run");
    fs::create_dir_all(profile.join(".fabric/server"))?;
    super::prepare_game_directory(&profile, true)
}

const MAIN: &str = "net.fabricmc.loader.impl.launch.server.FabricServerLauncher";
const LIBS: &str = "../../libs/a+b.jar ../../libs/local%20file.jar";

fn launcher_jar(path: &Path, main: &str, entry: &str, classpath: &str) -> Result<()> {
    let mut jar = ZipWriter::new(fs::File::create(path)?);
    jar.start_file("META-INF/MANIFEST.MF", SimpleFileOptions::default())?;
    write!(
        jar,
        "Manifest-Version: 1.0\r\nMain-Class: {main}\r\nClass-Path: {classpath}\r\n\r\n"
    )?;
    jar.start_file(
        "fabric-server-launch.properties",
        SimpleFileOptions::default(),
    )?;
    writeln!(jar, "launch.mainClass={entry}")?;
    jar.finish()?;
    Ok(())
}

// Dry-run the stock server to verify the dependency. Only the preflight
// executes, with synthetic pins inside this test's private Gradle project.
#[test]
#[ignore = "requires warm managed Gradle and offline Loom inputs"]
fn checked_offline_server() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().canonicalize()?;
    let game = root.join("café test profile");
    let tools = Tools::new(true)?;
    super::server_cache::write_inputs(&root)?;
    let versions = versions();
    let mc = versions["minecraft"];
    let loader = versions["loader"];
    let pins = serde_json::json!({
        "minecraft":mc, "loader":loader, "entry":"server.Main", "server":digest(b"server"),
        "libraries":[["first",digest(b"first")], ["second", digest(b"second")]]
    });
    fs::write(root.join("versions/26.4.1-server.json"), pins.to_string())?;

    let run = |args: &[&str], expected: bool| -> Result<String> {
        let result = super::gradle(&tools, &root)?
            .args(args)
            .arg("-PmodJar=unused.jar")
            .arg(format!("-PgameDir={}", game.display()))
            .output()?;
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.status.success(), expected, "{text}");
        if !expected {
            assert!(
                text.contains("Incomplete offline Fabric server profile"),
                "{text}"
            );
        }
        Ok(text)
    };
    let plan = run(&["fabricServer", "--dry-run"], true)?;
    assert!(plan.contains(":checkOfflineServer SKIPPED"), "{plan}");
    assert!(plan.contains(":fabricServer SKIPPED"), "{plan}");
    let folder = game.join(".fabric/server");
    let check = |expected| run(&["checkOfflineServer"], expected);
    check(false)?;
    assert!(!folder.exists());

    fs::create_dir_all(&folder)?;
    let log = game.join("test.log");
    fs::write(&log, "earlier run")?;
    let server = folder.join(format!("{mc}-server.jar"));
    let launcher = folder.join(format!("fabric-loader-server-{loader}-minecraft-{mc}.jar"));
    fs::write(&server, "server")?;
    fs::write(&launcher, "not a JAR")?;
    check(false)?;
    assert_eq!(fs::read(&launcher)?, b"not a JAR");
    let libs = game.join("libs");
    fs::create_dir(&libs)?;
    fs::write(libs.join("a+b.jar"), "first")?;
    let second = libs.join("local file.jar");
    fs::write(&second, "second")?;
    for (main, entry, cp) in [
        ("stale.Launcher", "server.Main", LIBS),
        (MAIN, "stale.Server", LIBS),
        (
            MAIN,
            "server.Main",
            "../../libs/a+b.jar https://example.invalid/lib.jar",
        ),
        (
            MAIN,
            "server.Main",
            "../../libs/local%20file.jar ../../libs/a+b.jar",
        ),
    ] {
        launcher_jar(&launcher, main, entry, cp)?;
        check(false)?;
    }
    launcher_jar(&launcher, MAIN, "server.Main", LIBS)?;
    let original = fs::read(&launcher)?;
    check(true)?;
    fs::remove_file(&second)?;
    check(false)?;
    for content in ["", "broken"] {
        fs::write(&second, content)?;
        check(false)?;
        assert_eq!(fs::read(&second)?, content.as_bytes());
    }
    fs::write(&second, "second")?;
    fs::write(&server, "broken")?;
    check(false)?;
    assert_eq!(fs::read(&server)?, b"broken");
    fs::write(&server, "server")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let target = root.join("elsewhere.jar");
        fs::rename(&launcher, &target)?;
        symlink(&target, &launcher)?;
        let library = root.join("library.jar");
        fs::rename(&second, &library)?;
        symlink(&library, &second)?;
        check(true)?;
        fs::remove_file(library)?;
        check(false)?;
    }
    assert_eq!(fs::read(&launcher)?, original);
    assert_eq!(fs::read(&log)?, b"earlier run");
    Ok(())
}
