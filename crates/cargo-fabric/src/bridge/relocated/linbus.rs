//! The four LinBus modules form one public API. Their JVM names must match
//! companion mods. Keep every runtime class, without merging JPMS descriptors.
use super::{Tools, hooks, jar};
use anyhow::{Result, ensure};
use std::{borrow::Cow, io::Cursor, io::Read};
use zip::ZipArchive;

pub(super) const ID: &str = "lin-bus-0.2.0";
const NOTICE: &str = "META-INF/licenses/lin-bus-0.2.0.txt";
const LICENSE: &[u8] = include_bytes!("linbus/NOTICE.txt");

pub(super) fn package(tools: &Tools, files: &mut jar::Files<'_>) -> Result<()> {
    let inputs = tools.bundled_inputs(ID)?;
    ensure!(inputs.len() == 4, "incomplete {ID} dependency closure");
    let mut classes = jar::Files::new();
    for input in inputs {
        let mut archive = ZipArchive::new(Cursor::new(input))?;
        ensure!(!archive.has_duplicate_names(), "duplicate {ID} input entry");
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            let name = entry.name()?;
            if name.ends_with('/')
                || matches!(name.as_ref(), "META-INF/MANIFEST.MF" | "module-info.class")
            {
                continue;
            }
            ensure!(
                name.starts_with("org/enginehub/linbus/") && name.ends_with(".class"),
                "unexpected {ID} input {name}"
            );
            let name = name.into_owned();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes)?;
            hooks::insert_class(name, bytes, &mut classes)?;
        }
    }
    ensure!(classes.len() == 113, "unexpected {ID} class inventory");
    classes.insert(NOTICE.to_owned(), Cow::Borrowed(LICENSE));
    for name in classes.keys() {
        ensure!(!files.contains_key(name), "duplicate {ID} entry {name}");
    }
    files.append(&mut classes);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{bridge::relocated, tools::run};
    use serde_json::json;
    use std::fs;

    #[test]
    fn require_an_explicit_complete_group() -> Result<()> {
        let root = tempfile::tempdir()?;
        let tools = Tools::in_directory(root.path(), true)?;
        let mut files = jar::Files::new();
        for invalid in [
            json!([]),
            json!([ID, ID]),
            json!(ID),
            json!(["lin-bus-tree"]),
        ] {
            let settings = json!({"java-sources":"bridge","java-bundled":invalid});
            assert!(relocated::package(&tools, &settings, &mut files).is_err());
        }
        let mut settings = json!({"java-bundled":[ID]});
        assert!(relocated::enabled(&settings));
        assert!(relocated::package(&tools, &settings, &mut files).is_err());
        assert!(!root.path().join("downloads").exists());
        settings["java-sources"] = json!("bridge");
        let error = relocated::package(&tools, &settings, &mut files).unwrap_err();
        assert!(error.to_string().contains("missing verified cache entry"));
        assert!(files.is_empty());
        Ok(())
    }

    #[test]
    #[ignore = "requires managed JDK 25 and pinned LinBus APIs"]
    fn checked_linbus() -> Result<()> {
        let tools = Tools::new(true)?;
        let settings = json!({"java-sources":"bridge", "java-bundled":[ID]});
        let mut files = jar::Files::new();
        relocated::package(&tools, &settings, &mut files)?;
        assert_eq!(files.len(), 114);
        assert_eq!(files[NOTICE].as_ref(), LICENSE);
        let key = "org/enginehub/linbus/tree/LinCompoundTag.class";
        for duplicate in [key, NOTICE] {
            let mut supplied = jar::Files::from([(duplicate.into(), files[duplicate].clone())]);
            assert!(relocated::package(&tools, &settings, &mut supplied).is_err());
            assert_eq!(supplied.len(), 1);
        }
        let temp = tempfile::tempdir()?;
        let cp = crate::bridge::javac::stage_classes(temp.path(), &files)?;
        tools.check_relocation(&[], std::slice::from_ref(&cp))?;
        assert!(
            tools
                .check_relocation(std::slice::from_ref(&cp), std::slice::from_ref(&cp))
                .is_err()
        );
        assert!(relocated::verify(&tools, &settings, &cp).is_err());
        let source = temp.path().join("Test.java");
        fs::write(
            &source,
            r#"
            import org.enginehub.linbus.tree.LinCompoundTag;
            import org.enginehub.linbus.format.snbt.LinStringIO;
            class Test {
                public static void main(String[] args) throws Exception {
                    var tag = LinCompoundTag.builder().putString("id", "minecraft:chest").putInt("x", 2).build();
                    var text = LinStringIO.writeToString(tag);
                    var copy = LinCompoundTag.readFrom(LinStringIO.readFromString(text));
                    if (!tag.equals(copy) || tag.hashCode() != copy.hashCode()) throw new AssertionError(text);
                }
            }"#,
        )?;
        run(tools
            .java("java")?
            .args(["-Xverify:all", "-cp"])
            .arg(cp)
            .arg(source))
    }
}
