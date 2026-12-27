//! Emit only content adapters selected by linked registrations.
use super::{Mod, Plan, hooks};
use anyhow::{Result, ensure};
use cafebabe::{MethodAccessFlags as Method, ParseOptions};
use std::{fs::File, io::Read, path::Path, process::Command};
use zip::ZipArchive;

const MOBS: &str = include_str!("../../../../java/bridge/content/ContentMobs.java.in");
const ITEMS: &str = include_str!("../../../../java/bridge/content/ContentItems.java.in");

pub(super) fn compile(m: &Mod, plan: &Plan, tmp: &Path, javac: &mut Command) -> Result<()> {
    if plan.includes("content.mob_render") {
        ensure!(
            m.flags & 2 != 0,
            "mob renderers require a ClientModInitializer"
        );
        hooks::source(
            tmp,
            &format!("{}.ContentAppearance", m.namespace),
            &super::selected(
                include_str!("../../../../java/bridge/content/ContentAppearance.java.in"),
                |key| plan.includes(key),
            ),
            javac,
        )?;
        hooks::source(
            tmp,
            &format!("{}.ContentRenderers", m.namespace),
            &super::selected(
                include_str!("../../../../java/bridge/content/ContentRenderers.java.in"),
                |key| plan.includes(key),
            ),
            javac,
        )?;
    }
    if plan.includes("content.mob_attributes") {
        hooks::source(
            tmp,
            &format!("{}.ContentAttributes", m.namespace),
            &include_str!("../../../../java/bridge/content/ContentAttributes.java.in")
                .replace("@ID@", &m.id),
            javac,
        )?;
    }
    if plan.includes("content.mob_goals") {
        hooks::source(
            tmp,
            &format!("{}.ContentGoals", m.namespace),
            include_str!("../../../../java/bridge/content/ContentGoals.java.in"),
            javac,
        )?;
    }
    if plan.includes("content.mob_spawn") {
        hooks::source(
            tmp,
            &format!("{}.ContentSpawn", m.namespace),
            &super::selected(
                include_str!("../../../../java/bridge/content/ContentSpawn.java.in"),
                |key| plan.includes(key),
            ),
            javac,
        )?;
    }
    if plan.includes("content.mobs") {
        hooks::source(
            tmp,
            &format!("{}.ContentMobs", m.namespace),
            &super::selected(MOBS, |key| plan.includes(key)).replace("@ID@", &m.id),
            javac,
        )?;
    }
    if plan.includes("content.blocks") {
        hooks::source(
            tmp,
            &format!("{}.ContentBlocks", m.namespace),
            &super::selected(
                include_str!("../../../../java/bridge/content/ContentBlocks.java.in"),
                |key| plan.includes(key),
            )
            .replace("@ID@", &m.id),
            javac,
        )?;
    }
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
    let mobs = plan.includes("content.mobs");
    let render = plan.includes("content.mob_render");
    inspect_writer(archive, prefix, "ContentRenderers", render)?;
    for (name, selected) in [
        ("ContentAttributes", plan.includes("content.mob_attributes")),
        (
            "ContentAttributes$Entry",
            plan.includes("content.mob_attributes"),
        ),
        ("ContentGoals", plan.includes("content.mob_goals")),
        ("ContentGoals$Rule", plan.includes("content.mob_goals")),
        ("ContentSpawn", plan.includes("content.mob_spawn")),
        ("ContentAppearance", render),
        (
            "ContentAppearance$Layer",
            plan.includes("content.mob_layers"),
        ),
        (
            "ContentRenderers$Overlay",
            plan.includes("content.mob_layers"),
        ),
        ("ContentAppearance$Cube", render),
        ("ContentRenderers$State", render),
        ("ContentRenderers$Geometry", render),
    ] {
        ensure!(
            archive
                .index_for_name(&format!("{prefix}/{name}.class"))
                .is_some()
                == selected,
            "missing or unexpected mob adapter {name}"
        );
    }
    inspect_writer(archive, prefix, "ContentMobs", mobs)?;
    ensure!(
        archive
            .index_for_name(&format!("{prefix}/ContentMobs$Actor.class"))
            .is_some()
            == mobs,
        "missing or unexpected mob implementation"
    );
    ensure!(
        archive
            .index_for_name(&format!("{prefix}/ContentBlocks$Active.class"))
            .is_some()
            == plan.includes("content.block_use"),
        "missing or unexpected active block implementation"
    );
    inspect_writer(
        archive,
        prefix,
        "ContentBlocks",
        plan.includes("content.blocks"),
    )?;
    inspect_writer(
        archive,
        prefix,
        "ContentItems",
        plan.includes("content.items"),
    )?;
    ensure!(
        archive
            .index_for_name(&format!("{prefix}/ContentItems$Active.class"))
            .is_some()
            == plan.includes("content.item_use"),
        "missing or unexpected active item implementation"
    );
    Ok(())
}

fn inspect_writer(
    archive: &mut ZipArchive<File>,
    prefix: &str,
    name: &str,
    selected: bool,
) -> Result<()> {
    let class = format!("{prefix}/{name}");
    let path = format!("{class}.class");
    ensure!(
        archive.index_for_name(&path).is_some() == selected,
        "missing or unexpected content registration helper {path}"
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
            "incorrect {name}.install signature"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fabric_codegen::usage::{Mode, Selection};

    #[test]
    fn only_linked_content_registration_emits_a_writer() -> Result<()> {
        let mut m: Mod = serde_json::from_value(serde_json::json!({
            "package": "sample", "id": "sample", "class": "Sample",
            "namespace": "dev.example", "symbol": "sample_initialize"
        }))?;
        for (mode, calls, selected) in [
            (Mode::Selected, vec!["content.mob_predicate"], false),
            (Mode::Selected, vec!["content.mob_spawn"], false),
            (Mode::Selected, vec!["content.mob_render"], false),
            (Mode::Selected, vec!["content.mob_animation"], false),
            (Mode::Selected, vec!["content.mob_layers"], false),
            (Mode::Selected, vec!["content.mobs"], false),
            (Mode::Selected, vec!["content.mob_attributes"], false),
            (Mode::Selected, vec!["content.mob_goals"], false),
            (
                Mode::Selected,
                vec!["content.mob_attributes", "content.mob_goals"],
                false,
            ),
            (Mode::Selected, vec!["content.spawn_egg"], true),
            (Mode::Selected, vec!["content.blocks"], false),
            (Mode::Selected, vec!["content.block_use"], false),
            (
                Mode::Selected,
                vec!["content.block_use", "content.block_item"],
                true,
            ),
            (Mode::Selected, vec!["content.block_item"], true),
            (
                Mode::Selected,
                vec!["content.blocks", "content.items"],
                true,
            ),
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
            let render = plan.includes("content.mob_render");
            let spawn = plan.includes("content.mob_spawn");
            if render {
                m.flags = 1;
                assert!(compile(&m, &plan, tmp.path(), &mut javac).is_err());
            }
            m.flags = 3;
            compile(&m, &plan, tmp.path(), &mut javac)?;
            let pkg = tmp.path().join("dev/example");
            assert_eq!(pkg.join("ContentRenderers.java").exists(), render);
            assert_eq!(pkg.join("ContentAppearance.java").exists(), render);
            if render {
                let java = std::fs::read_to_string(pkg.join("ContentRenderers.java"))?;
                assert_eq!(
                    java.contains("class Overlay"),
                    plan.includes("content.mob_layers")
                );
                assert_eq!(
                    java.contains("void setupAnim"),
                    plan.includes("content.mob_animation")
                );
            }
            if spawn {
                let source = std::fs::read_to_string(pkg.join("ContentSpawn.java"))?;
                assert_eq!(
                    source.contains("ContentMobApi.canSpawn("),
                    plan.includes("content.mob_predicate")
                );
            }
            assert_eq!(pkg.join("ContentSpawn.java").exists(), spawn);
            let attributes = plan.includes("content.mob_attributes");
            let goals = plan.includes("content.mob_goals");
            assert_eq!(pkg.join("ContentAttributes.java").exists(), attributes);
            assert_eq!(pkg.join("ContentGoals.java").exists(), goals);
            let blocks = plan.includes("content.blocks");
            assert_eq!(pkg.join("ContentBlocks.java").exists(), blocks);
            if blocks {
                let source = std::fs::read_to_string(pkg.join("ContentBlocks.java"))?;
                assert_eq!(
                    source.contains("ContentApi.useBlock("),
                    plan.includes("content.block_use")
                );
                assert!(source.contains("ContentApi.blocks("));
                assert!(!source.contains("@ID@") && !source.contains("net.minecraft.client."));
            }
            let file = tmp.path().join("dev/example/ContentItems.java");
            assert_eq!(file.exists(), selected);
            let mobs = plan.includes("content.mobs");
            let actors = tmp.path().join("dev/example/ContentMobs.java");
            assert_eq!(actors.exists(), mobs);
            assert_eq!(
                javac.get_args().count(),
                usize::from(selected)
                    + usize::from(blocks)
                    + usize::from(mobs)
                    + usize::from(attributes)
                    + usize::from(goals)
                    + usize::from(spawn)
                    + 2 * usize::from(render)
            );
            if mobs {
                let source = std::fs::read_to_string(actors)?;
                assert!(source.contains("ContentMobApi.create(slot, getId())"));
                assert!(!source.contains("@ID@") && !source.contains("net.minecraft.client."));
            }
            if selected {
                let source = std::fs::read_to_string(file)?;
                assert_eq!(
                    source.contains("BlockItem"),
                    plan.includes("content.block_item")
                );
                assert!(source.contains("ContentApi.items("));
                assert_eq!(
                    source.contains("SpawnEggItem"),
                    plan.includes("content.spawn_egg")
                );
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
