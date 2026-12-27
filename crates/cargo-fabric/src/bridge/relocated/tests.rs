use super::*;
use serde_json::json;
use std::fs;

fn settings() -> Value {
    json!({"java-sources":"bridge","java-relocated":[{
        "library":ID, "packages":{"net.kyori.adventure":"app.hidden"}
    }]})
}

#[test]
fn opt_in_only() -> Result<()> {
    let home = tempfile::tempdir()?;
    let tools = Tools::in_directory(home.path(), true)?;
    let mut files = jar::Files::new();
    package(&tools, &json!({}), &mut files)?;
    assert!(files.is_empty());
    let obsolete = json!({"java-bundled": ["obsolete"]});
    assert!(enabled(&obsolete));
    assert!(package(&tools, &obsolete, &mut files).is_err());
    let mut invalid = settings();
    for name in ["", "java.util", "net.kyori.adventure", "app/../text"] {
        invalid["java-relocated"][0]["packages"][PACKAGE] = json!(name);
        assert!(package(&tools, &invalid, &mut files).is_err());
    }
    let mut invalid = settings();
    invalid["java-relocated"][0]["packages"]["extra"] = json!("app.hidden");
    assert!(package(&tools, &invalid, &mut files).is_err());
    let mut invalid = settings();
    invalid["java-relocated"][0]["library"] = json!("unreviewed");
    assert!(package(&tools, &invalid, &mut files).is_err());
    invalid["java-relocated"] = json!([]);
    assert!(package(&tools, &invalid, &mut files).is_err());
    assert!(!home.path().join("downloads").exists());
    let missing = package(&tools, &settings(), &mut files).unwrap_err();
    assert!(missing.to_string().contains("missing verified cache entry"));
    fs::write(
        home.path()
            .join("downloads")
            .join(INPUTS[0].1)
            .join("adventure-api-5.2.0.jar"),
        b"corrupt",
    )?;
    assert!(package(&tools, &settings(), &mut files).is_err());
    assert!(files.is_empty());
    Ok(())
}

#[test]
fn classpath_ownership() -> Result<()> {
    use zip::{ZipWriter, write::SimpleFileOptions};
    let tmp = tempfile::tempdir()?;
    let tools = Tools::in_directory(tmp.path(), true)?;
    let path = tmp.path().join("classes.jar");
    let mut writer = ZipWriter::new(File::create(&path)?);
    writer.start_file("app/text/Component.class", SimpleFileOptions::default())?;
    drop(writer.finish()?);
    let cp = std::slice::from_ref(&path);
    tools.check_relocation(&[], cp)?;
    assert!(tools.check_relocation(cp, cp).is_err());
    assert!(
        tools
            .check_relocation(&[], &[path.clone(), path.clone()])
            .is_err()
    );
    use std::io::Write;
    let large = tools.test_classpath().remove(0);
    fs::create_dir_all(large.parent().unwrap())?;
    let mut writer = ZipWriter::new(File::create(&large)?);
    writer.start_file("META-INF/MANIFEST.MF", SimpleFileOptions::default())?;
    writer.write_all(&vec![b' '; 1024 * 1024 + 1])?;
    writer.start_file("game/Server.class", SimpleFileOptions::default())?;
    drop(writer.finish()?);
    tools.check_relocation(std::slice::from_ref(&large), cp)?;
    assert!(
        tools
            .check_relocation(&[], &[large.clone(), path.clone()])
            .is_err()
    );
    fs::copy(&path, &large)?;
    assert!(tools.check_relocation(&[large], cp).is_err());
    let module = tmp.path().join("m.jar");
    let mut writer = ZipWriter::new(File::create(&module)?);
    writer.start_file("META-INF/MANIFEST.MF", SimpleFileOptions::default())?;
    writer.write_all(b"Manifest-Version: 1.0\nMulti-Release: true\n\n")?;
    writer.start_file(
        "META-INF/versions/25/app/text/Component.class",
        SimpleFileOptions::default(),
    )?;
    drop(writer.finish()?);
    let other = tmp.path().join("other.jar");
    fs::copy(&module, &other)?;
    assert!(
        tools
            .check_relocation(&[], &[module.clone(), path.clone()])
            .is_err()
    );
    let empty = tmp.path().join("empty.jar");
    drop(ZipWriter::new(File::create(&empty)?).finish()?);
    tools.check_relocation(&[], &[module.clone(), empty.clone()])?;
    let collision = tools
        .check_relocation(&[], &[module, other, empty])
        .unwrap_err()
        .to_string();
    assert!(
        collision.contains("m.jar")
            && collision.contains("other.jar")
            && collision.contains("app/text/Component")
    );
    Ok(())
}

#[test]
#[ignore = "requires the managed JDK, pinned API and native fixture"]
fn checked_relocation() -> Result<()> {
    use crate::{bridge, native::Project, tools};
    let tools = Tools::new(false)?;
    let mut project = Project::find(Some("adapters-fixture"), None)?;
    let library = project.build(&tools, &tools::platform(), true, false)?;
    let root = tempfile::tempdir_in(&project.target)?;
    project.target = root.path().join("out");
    project.package.manifest_path = root.path().join("Cargo.toml").try_into()?;
    project.package.metadata = json!({"fabric":settings()});
    fs::create_dir(root.path().join("bridge"))?;
    fs::write(
        root.path().join("bridge/Consumer.java"),
        "package app; public final class Consumer {
           public app.hidden.text.Component text() { return app.hidden.text.Component.text(\"value\"); }
           public app.hidden.key.Key key;
         }",
    )?;
    let libs = std::slice::from_ref(&library);
    for tool in [&tools, &Tools::in_directory(&tools.root, true)?] {
        let path = bridge::package(tool, &project, libs, "-relocated")?;
        bridge::verify(tool, &project, &path)?;
        let mut archive = ZipArchive::new(File::open(path)?)?;
        assert!(archive.by_name("app/Consumer.class").is_ok());
        for item in archive.file_names() {
            let name = item?;
            assert!(
                !name.starts_with("net/kyori/")
                    && !name.starts_with("org/jetbrains/")
                    && !name.starts_with("org/jspecify/")
                    && !name.ends_with("module-info.class")
                    && !name.ends_with(".jar"),
                "{name}"
            );
        }
    }
    Ok(())
}
