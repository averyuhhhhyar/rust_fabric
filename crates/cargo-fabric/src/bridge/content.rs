//! Emit the registry writer only when native code actually registers items.
use super::{Mod, Plan, hooks};
use anyhow::{Result, ensure};
use cafebabe::{MethodAccessFlags as Method, ParseOptions};
use std::{fs::File, io::Read, path::Path, process::Command};
use zip::ZipArchive;

const ITEMS: &str = include_str!("../../../../java/bridge/content/ContentItems.java.in");

pub(super) fn compile(m: &Mod, plan: &Plan, tmp: &Path, javac: &mut Command) -> Result<()> {
    if plan.includes("content.items") {
        hooks::source(
            tmp,
            &format!("{}.ContentItems", m.namespace),
            &super::selected(ITEMS, |key| plan.includes(key)).replace("@ID@", &m.id),
            javac,
        )?;
    }
    Ok(())
}

pub(super) fn inspect(archive: &mut ZipArchive<File>, prefix: &str, plan: &Plan) -> Result<()> {
    let class = format!("{prefix}/ContentItems");
    let path = format!("{class}.class");
    let selected = plan.includes("content.items");
    ensure!(
        archive.index_for_name(&path).is_some() == selected,
        "missing or unexpected item registration helper {path}"
    );
    ensure!(
        archive
            .index_for_name(&format!("{class}$Active.class"))
            .is_some()
            == plan.includes("content.item_use"),
        "missing or unexpected active item implementation"
    );
    if selected {
        let mut bytes = Vec::new();
        archive.by_name(&path)?.read_to_end(&mut bytes)?;
        let adapter = cafebabe::parse_class_with_options(
            &bytes,
            ParseOptions::default().parse_bytecode(false),
        )?;
        ensure!(
            *adapter.this_class == class
                && adapter.methods.iter().any(|m| {
                    *m.name == *"install"
                        && m.descriptor.to_string() == "()V"
                        && m.access_flags.contains(Method::STATIC)
                        && !m.access_flags.intersects(Method::PRIVATE | Method::NATIVE)
                }),
            "incorrect ContentItems.install signature"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fabric_codegen::usage::{Mode, Selection};

    #[test]
    fn only_linked_item_registration_emits_a_writer() -> Result<()> {
        let m: Mod = serde_json::from_value(serde_json::json!({
            "package": "sample", "id": "sample", "class": "Sample",
            "namespace": "dev.example", "symbol": "sample_initialize"
        }))?;
        for (mode, calls, selected) in [
            (Mode::Selected, vec!["content.items"], true),
            (Mode::Selected, vec!["content.item_use"], true),
            (Mode::Selected, vec!["content.creative"], true),
            (Mode::Selected, vec!["table.items"], false),
            (Mode::Selected, vec![], false),
            (Mode::Full, vec![], false),
            (Mode::Full, vec!["content.items"], true),
        ] {
            let plan =
                Selection::new(mode, calls.into_iter().map(str::to_owned).collect()).plan()?;
            let tmp = tempfile::tempdir()?;
            let mut javac = Command::new("javac");
            compile(&m, &plan, tmp.path(), &mut javac)?;
            let file = tmp.path().join("dev/example/ContentItems.java");
            assert_eq!(file.exists(), selected);
            assert_eq!(javac.get_args().count(), usize::from(selected));
            if selected {
                let source = std::fs::read_to_string(file)?;
                assert!(source.contains("ContentApi.items("));
                assert!(source.contains("equals(\"sample\")"));
                assert!(!source.contains("@ID@"));
                assert_eq!(
                    source.contains("ContentApi.useItem("),
                    plan.includes("content.item_use")
                );
                assert_eq!(
                    source.contains("CreativeModeTabEvents"),
                    plan.includes("content.creative")
                );
            }
        }
        Ok(())
    }
}
