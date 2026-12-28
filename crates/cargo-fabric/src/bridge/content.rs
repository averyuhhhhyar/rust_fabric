//! Emit only content adapters selected by linked registrations.
use super::{Mod, Plan, hooks};
use anyhow::{Result, ensure};
use cafebabe::{MethodAccessFlags as Method, ParseOptions};
use std::{fs::File, io::Read, path::Path, process::Command};
use zip::ZipArchive;

const MOBS: &str = include_str!("../../../../java/bridge/content/ContentMobs.java.in");
const ITEMS: &str = include_str!("../../../../java/bridge/content/ContentItems.java.in");

pub(super) fn compile(m: &Mod, plan: &Plan, tmp: &Path, javac: &mut Command) -> Result<()> {
    if plan.includes("content.custom_fluids") {
        ensure!(
            m.flags & 2 != 0,
            "liquid models require a ClientModInitializer"
        );
        hooks::source(
            tmp,
            &format!("{}.ContentFluids", m.namespace),
            &include_str!("../../../../java/bridge/content/ContentFluids.java.in")
                .replace("@ID@", &m.id),
            javac,
        )?;
        hooks::source(
            tmp,
            &format!("{}.ContentFluidModels", m.namespace),
            include_str!("../../../../java/bridge/content/ContentFluidModels.java.in"),
            javac,
        )?;
    }
    if plan.includes("content.item_fluids") {
        hooks::source(
            tmp,
            &format!("{}.ContentItemFluids", m.namespace),
            &include_str!("../../../../java/bridge/content/ContentItemFluids.java.in")
                .replace("@ID@", &m.id),
            javac,
        )?;
    }
    if plan.includes("content.item_store") {
        hooks::source(
            tmp,
            &format!("{}.ContentInventory", m.namespace),
            include_str!("../../../../java/bridge/content/ContentInventory.java.in"),
            javac,
        )?;
    }
    if plan.includes("content.resource_lookup") {
        hooks::source(
            tmp,
            &format!("{}.ContentResourceLookup", m.namespace),
            include_str!("../../../../java/bridge/content/ContentResourceLookup.java.in"),
            javac,
        )?;
    }
    if plan.includes("content.resource_tank") {
        hooks::source(
            tmp,
            &format!("{}.ContentResourceTank", m.namespace),
            include_str!("../../../../java/bridge/content/ContentResourceTank.java.in"),
            javac,
        )?;
    }
    if plan.includes("content.fluid_tank") {
        hooks::source(
            tmp,
            &format!("{}.ContentFluidTank", m.namespace),
            include_str!("../../../../java/bridge/content/ContentFluidTank.java.in"),
            javac,
        )?;
    }
    if plan.includes("content.providers") {
        hooks::source(
            tmp,
            &format!("{}.ContentProviders", m.namespace),
            &super::selected(
                include_str!("../../../../java/bridge/content/ContentProviders.java.in"),
                |key| plan.includes(key),
            )
            .replace("@ID@", &m.id),
            javac,
        )?;
    }
    if plan.includes("content.components") {
        hooks::source(
            tmp,
            &format!("{}.ContentComponents", m.namespace),
            &super::selected(
                include_str!("../../../../java/bridge/content/ContentComponents.java.in"),
                |key| plan.includes(key),
            )
            .replace("@ID@", &m.id),
            javac,
        )?;
    }
    if plan.includes("protocol.install") {
        hooks::source(
            tmp,
            &format!("{}.ContentProtocols", m.namespace),
            &super::selected(
                include_str!("../../../../java/bridge/content/ContentProtocols.java.in"),
                |key| plan.includes(key),
            ),
            javac,
        )?;
    }
    if plan.includes("content.biome_features") {
        hooks::source(
            tmp,
            &format!("{}.ContentFeatures", m.namespace),
            &super::selected(
                include_str!("../../../../java/bridge/content/ContentFeatures.java.in"),
                |key| plan.includes(key),
            )
            .replace("@ID@", &m.id),
            javac,
        )?;
    }
    if plan.includes("content.attachments") {
        hooks::source(
            tmp,
            &format!("{}.ContentAttachments", m.namespace),
            &super::selected(
                include_str!("../../../../java/bridge/content/ContentAttachments.java.in"),
                |key| plan.includes(key),
            )
            .replace("@ID@", &m.id),
            javac,
        )?;
    }
    if plan.includes("content.registry_tables") {
        hooks::source(
            tmp,
            &format!("{}.ContentTables", m.namespace),
            &super::selected(
                include_str!("../../../../java/bridge/content/ContentTables.java.in"),
                |key| plan.includes(key),
            )
            .replace("@ID@", &m.id),
            javac,
        )?;
    }
    if plan.includes("content.creative_tabs") {
        hooks::source(
            tmp,
            &format!("{}.ContentTabs", m.namespace),
            &super::selected(
                include_str!("../../../../java/bridge/content/ContentTabs.java.in"),
                |key| plan.includes(key),
            )
            .replace("@ID@", &m.id),
            javac,
        )?;
    }
    if plan.includes("content.registry_sync") {
        hooks::source(
            tmp,
            &format!("{}.ContentSync", m.namespace),
            &super::selected(
                include_str!("../../../../java/bridge/content/ContentSync.java.in"),
                |key| plan.includes(key),
            ),
            javac,
        )?;
    }
    if plan.includes("content.rules") {
        hooks::source(
            tmp,
            &format!("{}.ContentRules", m.namespace),
            &super::selected(
                include_str!("../../../../java/bridge/content/ContentRules.java.in"),
                |key| plan.includes(key),
            )
            .replace("@ID@", &m.id),
            javac,
        )?;
    }
    if plan.includes("content.menus") {
        ensure!(
            m.flags & 2 != 0,
            "menus require a ClientModInitializer for the inventory screen"
        );
        hooks::source(
            tmp,
            &format!("{}.ContentMenus", m.namespace),
            &super::selected(
                include_str!("../../../../java/bridge/content/ContentMenus.java.in"),
                |key| plan.includes(key),
            )
            .replace("@ID@", &m.id),
            javac,
        )?;
        hooks::source(
            tmp,
            &format!("{}.ContentMenuScreens", m.namespace),
            include_str!("../../../../java/bridge/content/ContentMenuScreens.java.in"),
            javac,
        )?;
    }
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
    if plan.includes("content.attribute_instances") || plan.includes("content.attributes.base.v1") {
        hooks::source(
            tmp,
            &format!("{}.AttributeEvents", m.namespace),
            &super::selected(
                include_str!("../../../../java/bridge/content/AttributeEvents.java.in"),
                |key| plan.includes(key),
            )
            .replace("@ID@", &m.id),
            javac,
        )?;
    }
    if plan.includes("content.mob_attributes") {
        hooks::source(
            tmp,
            &format!("{}.ContentAttributes", m.namespace),
            &super::selected(
                include_str!("../../../../java/bridge/content/ContentAttributes.java.in"),
                |key| plan.includes(key),
            )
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
    if plan.includes("content.block_entity") {
        hooks::source(
            tmp,
            &format!("{}.ContentBlockEntity", m.namespace),
            &super::selected(
                include_str!("../../../../java/bridge/content/ContentBlockEntity.java.in"),
                |key| plan.includes(key),
            ),
            javac,
        )?;
    }
    if plan.includes("content.blocks.switch.v1") {
        hooks::source(
            tmp,
            &format!("{}.ContentSwitch", m.namespace),
            include_str!("../../../../java/bridge/content/ContentSwitch.java.in"),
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
            &super::selected(ITEMS, |key| match key {
                "content.creative_inline" => !combined_tabs(plan),
                _ => plan.includes(key),
            })
            .replace("@ID@", &m.id),
            javac,
        )?;
    }
    Ok(())
}

// In the combined path ContentItems forwards its ordered per-tab appends
// directly to ContentTabs, which installs a single listener per key.
pub(super) fn combined_tabs(plan: &Plan) -> bool {
    plan.includes("content.creative") && plan.includes("content.tab_edit")
}

pub(super) fn inspect(archive: &mut ZipArchive<File>, prefix: &str, plan: &Plan) -> Result<()> {
    for name in [
        "ContentBlockEntity",
        "ContentBlockEntity$Settings",
        "ContentBlockEntity$Data",
    ] {
        ensure!(
            archive
                .index_for_name(&format!("{prefix}/{name}.class"))
                .is_some()
                == plan.includes("content.block_entity"),
            "missing or unexpected block entity adapter {name}"
        );
    }

    inspect_writer(
        archive,
        prefix,
        "ContentTables",
        plan.includes("content.registry_tables"),
    )?;
    inspect_writer(
        archive,
        prefix,
        "ContentTabs",
        plan.includes("content.creative_tabs"),
    )?;
    let mobs = plan.includes("content.mobs");
    let attachments = plan.includes("content.attachments");
    inspect_writer(
        archive,
        prefix,
        "ContentProviders",
        plan.includes("content.providers"),
    )?;
    let containers = plan.includes("content.item_fluids");
    let liquids = plan.includes("content.custom_fluids");
    inspect_writer(archive, prefix, "ContentFluids", liquids)?;
    inspect_writer(archive, prefix, "ContentFluidModels", liquids)?;
    inspect_writer(archive, prefix, "ContentItemFluids", containers)?;
    let components = plan.includes("content.components");
    inspect_writer(archive, prefix, "ContentComponents", components)?;
    inspect_writer(
        archive,
        prefix,
        "ContentProtocols",
        plan.includes("protocol.install"),
    )?;
    inspect_writer(
        archive,
        prefix,
        "ContentFeatures",
        plan.includes("content.biome_features"),
    )?;
    inspect_writer(archive, prefix, "ContentAttachments", attachments)?;
    inspect_writer(
        archive,
        prefix,
        "ContentSync",
        plan.includes("content.registry_sync"),
    )?;
    let rules = plan.includes("content.rules");
    inspect_writer(archive, prefix, "ContentRules", rules)?;
    let menus = plan.includes("content.menus");
    inspect_writer(archive, prefix, "ContentMenus", menus)?;
    inspect_writer(archive, prefix, "ContentMenuScreens", menus)?;
    let render = plan.includes("content.mob_render");
    inspect_writer(archive, prefix, "ContentRenderers", render)?;
    for (name, selected) in [
        ("ContentFluids$Definition", liquids),
        ("ContentFluids$Model", liquids),
        ("ContentFluids$FlowBlock", liquids),
        ("ContentFluids$Liquid", liquids),
        ("ContentItemFluids$Rule", containers),
        ("ContentItemFluids$Port", containers),
        ("ContentInventory", plan.includes("content.item_store")),
        ("ContentInventory$Slot", plan.includes("content.item_store")),
        (
            "ContentResourceLookup",
            plan.includes("content.resource_lookup"),
        ),
        (
            "ContentResourceTank",
            plan.includes("content.resource_tank"),
        ),
        ("NativeBridge$GetterAccess", plan.includes("content.getter")),
        (
            "NativeBridge$TableAccess",
            plan.includes("content.table_read"),
        ),
        (
            "NativeBridge$GameEventAccess",
            plan.includes("content.game_event.emit.v1"),
        ),
        (
            "NativeBridge$LookupAccess",
            plan.includes("content.lookup_read"),
        ),
        (
            "NativeBridge$StorageAccess",
            plan.includes("content.storage_access"),
        ),
        ("ContentSwitch", plan.includes("content.blocks.switch.v1")),
        ("ContentFluidTank", plan.includes("content.fluid_tank")),
        ("ContentComponents$Entry", components),
        ("ContentAttachments$Definition", attachments),
        ("ContentAttachments$Entry", attachments),
        ("ContentRules$Definition", rules),
        ("ContentRules$Entry", rules),
        ("ContentMenus$Definition", menus),
        ("ContentMenus$Tray", menus),
        (
            "ContentMenus$Opening",
            plan.includes("content.menus.open.v1"),
        ),
        (
            "AttributeEvents",
            plan.includes("content.attribute_instances")
                || plan.includes("content.attributes.base.v1"),
        ),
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
            "missing or unexpected content adapter {name}"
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
            (Mode::Selected, vec!["content.attributes.base.v1"], false),
            (
                Mode::Selected,
                vec!["content.attributes.transient.v1"],
                false,
            ),
            (Mode::Selected, vec!["content.attributes.remove.v1"], false),
            (
                Mode::Selected,
                vec!["content.attributes.remove.v1", "content.mob_attributes"],
                false,
            ),
            (Mode::Selected, vec!["content.mob_attributes"], false),
            (Mode::Selected, vec!["content.mob_goals"], false),
            (
                Mode::Selected,
                vec!["content.mob_attributes", "content.mob_goals"],
                false,
            ),
            (Mode::Selected, vec!["content.spawn_egg"], true),
            (Mode::Selected, vec!["content.block_entity"], false),
            (Mode::Selected, vec!["content.block_tick"], false),
            (
                Mode::Selected,
                vec!["content.block_tick", "content.block_use"],
                false,
            ),
            (Mode::Selected, vec!["content.custom_fluids"], false),
            (Mode::Selected, vec!["content.item_fluids"], false),
            (Mode::Selected, vec!["content.fluids.fill.v1"], false),
            (Mode::Selected, vec!["content.fluids.drain.v1"], false),
            (Mode::Selected, vec!["content.item_store"], false),
            (Mode::Selected, vec!["content.resource_read"], false),
            (Mode::Selected, vec!["content.resource_tank"], false),
            (Mode::Selected, vec!["content.resources.insert.v1"], false),
            (Mode::Selected, vec!["content.resources.extract.v1"], false),
            (Mode::Selected, vec!["content.resources.move.v1"], false),
            (Mode::Selected, vec!["content.inventory_read"], false),
            (Mode::Selected, vec!["content.inventory.insert.v1"], false),
            (Mode::Selected, vec!["content.inventory.extract.v1"], false),
            (Mode::Selected, vec!["content.inventory.move.v1"], false),
            (Mode::Selected, vec!["content.fluids.move.v1"], false),
            (Mode::Selected, vec!["content.fluid_read"], false),
            (Mode::Selected, vec!["content.fluid_tank"], false),
            (Mode::Selected, vec!["content.fluids.insert.v1"], false),
            (Mode::Selected, vec!["content.fluids.extract.v1"], false),
            (Mode::Selected, vec!["content.fire_read"], false),
            (Mode::Selected, vec!["content.path_read"], false),
            (Mode::Selected, vec!["content.game_event.emit.v1"], false),
            (Mode::Selected, vec!["content.hero_gift"], false),
            (Mode::Selected, vec!["content.game_event"], false),
            (
                Mode::Selected,
                vec![
                    "content.game_event.emit.v1",
                    "content.game_event",
                    "content.block_lookup",
                ],
                false,
            ),
            (Mode::Selected, vec!["content.render_data"], false),
            (Mode::Selected, vec!["content.render_read"], false),
            (Mode::Selected, vec!["content.biome_read"], false),
            (Mode::Selected, vec!["content.block_lookup"], false),
            (Mode::Selected, vec!["content.entity_lookup"], false),
            (Mode::Selected, vec!["content.block_provider"], false),
            (Mode::Selected, vec!["content.entity_provider"], false),
            (Mode::Selected, vec!["content.block_fallback"], false),
            (Mode::Selected, vec!["content.entity_fallback"], false),
            (
                Mode::Selected,
                vec![
                    "content.block_provider",
                    "content.block_fallback",
                    "content.entity_fallback",
                ],
                false,
            ),
            (Mode::Selected, vec!["content.components"], false),
            (Mode::Selected, vec!["content.component_read"], false),
            (Mode::Selected, vec!["content.components.default.v1"], false),
            (Mode::Selected, vec!["content.components.set.v1"], false),
            (
                Mode::Selected,
                vec!["content.climate", "content.has_placement"],
                false,
            ),
            (
                Mode::Selected,
                vec!["content.vegetation", "content.valid_structure"],
                false,
            ),
            (Mode::Selected, vec!["content.biome_spawns"], false),
            (Mode::Selected, vec!["content.climate"], false),
            (
                Mode::Selected,
                vec!["content.climate", "content.vegetation"],
                false,
            ),
            (Mode::Selected, vec!["content.biome_ores"], false),
            (Mode::Selected, vec!["content.vegetation"], false),
            (
                Mode::Selected,
                vec!["content.biome_ores", "content.vegetation"],
                false,
            ),
            (Mode::Selected, vec!["content.attachments"], false),
            (
                Mode::Selected,
                vec!["content.attachments.observe.v1"],
                false,
            ),
            (Mode::Selected, vec!["content.attachment_read"], false),
            (Mode::Selected, vec!["content.attachments.set.v1"], false),
            (Mode::Selected, vec!["content.sync_add_item"], false),
            (Mode::Selected, vec!["content.sync_remap_block"], false),
            (
                Mode::Selected,
                vec![
                    "content.sync_add_fluid",
                    "content.sync_remap_entity_type",
                    "content.mobs",
                ],
                false,
            ),
            (Mode::Selected, vec!["content.tag_item"], false),
            (Mode::Selected, vec!["content.tag_structure"], false),
            (Mode::Selected, vec!["protocol.register"], false),
            (Mode::Selected, vec!["protocol.order"], false),
            (Mode::Selected, vec!["protocol.version"], false),
            (Mode::Selected, vec!["protocol.remote"], false),
            (Mode::Selected, vec!["protocol.get"], false),
            (Mode::Selected, vec!["protocol.all"], false),
            (Mode::Selected, vec!["content.server_data"], false),
            (Mode::Selected, vec!["content.rules"], false),
            (Mode::Selected, vec!["content.rule_read"], false),
            (Mode::Selected, vec!["content.rules.set.v1"], false),
            (Mode::Selected, vec!["content.rule_change"], false),
            (Mode::Selected, vec!["content.menus"], false),
            (Mode::Selected, vec!["content.menus.open.v1"], false),
            (Mode::Selected, vec!["content.menu_payload"], false),
            (Mode::Selected, vec!["content.menu_slot"], false),
            (Mode::Selected, vec!["content.blocks"], false),
            (Mode::Selected, vec!["content.blocks.switch.v1"], false),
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
            (Mode::Selected, vec!["content.food"], true),
            (Mode::Selected, vec!["content.item_use"], true),
            (Mode::Selected, vec!["content.creative"], true),
            (Mode::Selected, vec!["content.weathering"], false),
            (Mode::Selected, vec!["content.fire_block"], false),
            (Mode::Selected, vec!["content.flame_block"], false),
            (Mode::Selected, vec!["content.flame_tag"], false),
            (Mode::Selected, vec!["content.sound"], false),
            (Mode::Selected, vec!["content.fire_tag"], false),
            (Mode::Selected, vec!["content.fire_odds"], false),
            (Mode::Selected, vec!["content.static_path"], false),
            (Mode::Selected, vec!["content.copper_collection"], false),
            (Mode::Selected, vec!["content.dynamic_path"], false),
            (Mode::Selected, vec!["content.land_path"], false),
            (Mode::Selected, vec!["content.oxidation"], false),
            (Mode::Selected, vec!["content.waxing"], false),
            (Mode::Selected, vec!["content.farmer_compost"], false),
            (
                Mode::Selected,
                vec![
                    "content.flame_tag",
                    "content.flame_block",
                    "content.fire_tag",
                    "content.fire_odds",
                    "content.dynamic_path",
                    "content.land_path",
                    "content.oxidation",
                    "content.waxing",
                    "content.farmer_compost",
                    "content.weathering",
                    "content.creative",
                ],
                true,
            ),
            (Mode::Selected, vec!["content.tab_create"], false),
            (Mode::Selected, vec!["content.tab_edit"], false),
            (
                Mode::Selected,
                vec!["content.tab_edit", "content.creative"],
                true,
            ),
            (
                Mode::Selected,
                vec!["content.tab_create", "content.creative"],
                true,
            ),
            (
                Mode::Selected,
                vec!["content.tab_create", "content.tab_edit", "content.creative"],
                true,
            ),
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
            let menus = plan.includes("content.menus");
            let liquids = plan.includes("content.custom_fluids");
            if render || menus || liquids {
                m.flags = 1;
                assert!(compile(&m, &plan, tmp.path(), &mut javac).is_err());
            }
            m.flags = 3;
            compile(&m, &plan, tmp.path(), &mut javac)?;
            let pkg = tmp.path().join("dev/example");
            let attachments = plan.includes("content.attachments");
            let containers = plan.includes("content.item_fluids");
            let common = pkg.join("ContentFluids.java");
            assert_eq!(common.exists(), liquids);
            assert_eq!(pkg.join("ContentFluidModels.java").exists(), liquids);
            if liquids {
                let source = std::fs::read_to_string(common)?;
                assert!(!source.contains("@ID@") && !source.contains(".client."));
            }
            assert_eq!(pkg.join("ContentItemFluids.java").exists(), containers);
            assert_eq!(
                pkg.join("ContentResourceTank.java").exists(),
                plan.includes("content.resource_tank")
            );
            assert_eq!(
                pkg.join("ContentResourceLookup.java").exists(),
                plan.includes("content.resource_lookup")
            );
            assert_eq!(
                pkg.join("ContentInventory.java").exists(),
                plan.includes("content.item_store")
            );
            let tank = plan.includes("content.fluid_tank");
            assert_eq!(pkg.join("ContentFluidTank.java").exists(), tank);
            if pkg.join("ContentBlockEntity.java").exists() {
                assert_eq!(
                    std::fs::read_to_string(pkg.join("ContentBlockEntity.java"))?
                        .contains("FluidStorage.SIDED"),
                    tank
                );
            }
            let providers = pkg.join("ContentProviders.java");
            assert_eq!(providers.exists(), plan.includes("content.providers"));
            if providers.exists() {
                let java = std::fs::read_to_string(providers)?;
                assert_eq!(
                    java.contains("registerForBlocks("),
                    plan.includes("content.block_provider")
                );
                assert_eq!(
                    java.contains("registerForTypes("),
                    plan.includes("content.entity_provider")
                );
                let block = plan.includes("content.block_fallback");
                let entity = plan.includes("content.entity_fallback");
                assert_eq!(java.contains("blockFallbacks"), block);
                assert_eq!(java.contains("entityFallbacks"), entity);
                assert_eq!(
                    java.matches("registerFallback(").count(),
                    usize::from(block) + usize::from(entity)
                );
                assert!(!java.contains("net.minecraft.client.") && !java.contains("@ID@"));
            }
            let native = super::super::bridge(&m, &[], &plan)?;
            assert_eq!(
                native.contains("blockLookup("),
                plan.includes("content.block_lookup")
            );
            assert_eq!(
                native.contains("entityLookup("),
                plan.includes("content.entity_lookup")
            );
            for (call, feature) in [
                ("class TableAccess", "content.table_read"),
                ("landPathAt(", "content.path_read"),
                ("LandPathTypeRegistry.getPathType(", "content.path_read"),
                ("fireOdds(", "content.fire_read"),
                ("FlammableBlockRegistry.getInstance(", "content.fire_read"),
                ("class GameEventAccess", "content.game_event.emit.v1"),
                ("emitGameEvent(", "content.game_event.emit.v1"),
                ("level.gameEvent(", "content.game_event.emit.v1"),
                ("class GetterAccess", "content.getter"),
                ("blockRenderData(", "content.render_read"),
                ("getBlockEntityRenderData(", "content.render_read"),
                ("biomeId(", "content.biome_read"),
                ("getBiomeFabric(", "content.biome_read"),
                ("class LookupAccess", "content.lookup_read"),
                ("class StorageAccess", "content.storage_access"),
                ("storageHand(", "content.storage_hand"),
                ("FluidStorage.ITEM", "content.storage_hand"),
                ("storageUpdate(", "content.storage_update"),
                ("storageSnapshot(", "content.storage_read"),
                ("storageTransfer(", "content.storage_write"),
                ("storage.insert(", "content.storage_insert"),
                ("storage.extract(", "content.storage_extract"),
                ("StorageUtil.move(", "content.storage_move"),
                ("ContentResourceLookup.get(", "content.resource_access"),
                ("ItemStorage.SIDED", "content.inventory_access"),
                ("FluidStorage.SIDED", "content.fluid_access"),
            ] {
                assert_eq!(
                    native.contains(call),
                    plan.includes(feature),
                    "{call} retained for {feature}"
                );
            }
            let components = plan.includes("content.components");
            let component_source = pkg.join("ContentComponents.java");
            assert_eq!(component_source.exists(), components);
            if components {
                assert!(super::super::needs_netty(&plan));
                let java = std::fs::read_to_string(component_source)?;
                assert!(!java.contains("net.minecraft.client.") && !java.contains("@ID@"));
                for (key, method, exposed) in [
                    (
                        "content.components.default.v1",
                        "context.modify(",
                        "componentDefault(",
                    ),
                    ("content.component_read", "stack.get(", "componentRead("),
                    ("content.components.set.v1", "stack.set(", "componentWrite("),
                ] {
                    assert_eq!(java.contains(method), plan.includes(key));
                    assert_eq!(native.contains(exposed), plan.includes(key));
                }
            }
            let installer = pkg.join("ContentProtocols.java");
            let protocols = plan.includes("protocol.install");
            assert_eq!(installer.exists(), protocols);
            assert_eq!(native.contains("ContentProtocols.install()"), protocols);
            if protocols {
                let source = std::fs::read_to_string(installer)?;
                assert_eq!(
                    source.contains("ModProtocolRegistry.register("),
                    plan.includes("protocol.register")
                );
                assert_eq!(
                    source.contains("addDisplayOrdering("),
                    plan.includes("protocol.order")
                );
            }
            for (key, method) in [
                ("version", "String remoteVersion("),
                ("remote", "byte[] remoteProtocols("),
                ("all", "byte[] localProtocols("),
                ("get", "byte[] localProtocol("),
                ("rows", "void protocolField("),
                ("local", "void protocolEntry("),
            ] {
                assert_eq!(
                    native.contains(method),
                    plan.includes(&format!("protocol.{key}"))
                );
            }
            let features = plan.includes("content.biome_features");
            let feature_source = pkg.join("ContentFeatures.java");
            assert_eq!(feature_source.exists(), features);
            assert_eq!(native.contains("ContentFeatures.install()"), features);
            if features {
                let java = std::fs::read_to_string(feature_source)?;
                assert_eq!(
                    java.contains("context.hasPlacedFeature("),
                    plan.includes("content.has_placement")
                );
                assert_eq!(
                    java.contains("context.validForStructure("),
                    plan.includes("content.valid_structure")
                );
                assert!(!java.contains("net.minecraft.client.") && !java.contains("@ID@"));
                assert_eq!(
                    java.contains("BiomeModifications.addFeature("),
                    plan.includes("content.placements")
                );
                assert_eq!(
                    java.contains("context.getMobSpawnSettings()"),
                    plan.includes("content.biome_spawns")
                );
                assert_eq!(
                    java.contains("BuiltInRegistries.ENTITY_TYPE.getOptional("),
                    plan.includes("content.biome_spawns")
                );
                assert_eq!(
                    java.contains("context.getWeather()"),
                    plan.includes("content.climate")
                );
                assert_eq!(
                    java.contains("context.getEffects()"),
                    plan.includes("content.climate")
                );
                assert_eq!(
                    java.contains("Decoration.UNDERGROUND_ORES"),
                    plan.includes("content.biome_ores")
                );
                assert_eq!(
                    java.contains("Decoration.VEGETAL_DECORATION"),
                    plan.includes("content.vegetation")
                );
            }
            let attachment_source = pkg.join("ContentAttachments.java");
            assert_eq!(attachment_source.exists(), attachments);
            if attachments {
                let java = std::fs::read_to_string(attachment_source)?;
                assert!(!java.contains("net.minecraft.client.") && !java.contains("@ID@"));
                let native = super::super::bridge(&m, &[], &plan)?;
                for (key, method, exposed) in [
                    (
                        "content.attachments.observe.v1",
                        "onAttachedSet(",
                        "attachmentWatch(",
                    ),
                    ("content.attachment_read", "getAttached(", "attachmentRead("),
                    (
                        "content.attachments.set.v1",
                        "setAttached(",
                        "attachmentWrite(",
                    ),
                ] {
                    assert_eq!(java.contains(method), plan.includes(key));
                    assert_eq!(native.contains(exposed), plan.includes(key));
                }
            }
            let tables = pkg.join("ContentTables.java");
            assert_eq!(tables.exists(), plan.includes("content.registry_tables"));
            if tables.exists() {
                let src = std::fs::read_to_string(tables)?;
                for (key, call) in [
                    (
                        "content.hero_gift",
                        "VillagerInteractionRegistries.registerGiftLootTable",
                    ),
                    ("content.sound", "SoundEvent.createFixedRangeEvent"),
                    ("content.game_event", "VibrationFrequencyRegistry.register"),
                    ("content.flame_block", "table.add(target, ignite, burn)"),
                    ("content.flame_tag", "table.add(group, ignite, burn)"),
                    ("content.fire_odds", ".add(block, ignite, burn)"),
                    ("content.fire_tag", ".add(tag, ignite, burn)"),
                    (
                        "content.land_path",
                        "LandPathTypeRegistry.register(block, here, nearby)",
                    ),
                    (
                        "content.static_path",
                        "LandPathTypeRegistry.register(block, (state, neighbor)",
                    ),
                    (
                        "content.copper_collection",
                        "OxidizableBlocksRegistry.registerWeatheringCopperBlocks(",
                    ),
                    (
                        "content.dynamic_path",
                        "LandPathTypeRegistry.registerDynamic(",
                    ),
                    ("content.oxidation", "registerNextStage"),
                    ("content.waxing", "registerWaxable"),
                    (
                        "content.farmer_compost",
                        "VillagerInteractionRegistries.registerCompostable",
                    ),
                ] {
                    assert_eq!(src.contains(call), plan.includes(key));
                }
            }
            if plan.includes("content.blocks") {
                let src = std::fs::read_to_string(pkg.join("ContentBlocks.java"))?;
                assert_eq!(
                    src.contains("new net.minecraft.world.level.block.FireBlock("),
                    plan.includes("content.fire_block")
                );
                assert_eq!(
                    src.contains("WeatheringCopperFullBlock"),
                    plan.includes("content.weathering")
                );
            }
            let tabs = pkg.join("ContentTabs.java");
            assert_eq!(tabs.exists(), plan.includes("content.creative_tabs"));
            let combined = super::combined_tabs(&plan);
            assert_eq!(
                native.contains("ContentTabs.install();"),
                tabs.exists() && !combined
            );
            if tabs.exists() {
                let source = std::fs::read_to_string(tabs)?;
                assert_eq!(
                    source.contains("FabricCreativeModeTab.builder()"),
                    plan.includes("content.tab_create")
                );
                assert_eq!(
                    source.contains("CreativeModeTabEvents.modifyOutputEvent"),
                    plan.includes("content.tab_edit")
                );
                assert!(!source.contains("net.minecraft.client.") && !source.contains("@ID@"));
            }
            let sync = pkg.join("ContentSync.java");
            assert_eq!(sync.exists(), plan.includes("content.registry_sync"));
            if sync.exists() {
                let source = std::fs::read_to_string(sync)?;
                assert!(native.contains("ContentSync.install();"));
                for (factory, feature) in [
                    ("RegistryEntryAddedCallback", "add"),
                    ("RegistryIdRemapCallback", "remap"),
                ] {
                    assert_eq!(
                        source.contains(factory),
                        plan.includes(&format!("content.sync_{feature}"))
                    );
                    for kind in ["item", "block", "fluid", "entity_type"] {
                        let reg = kind.to_uppercase();
                        assert_eq!(
                            source.contains(&format!("{factory}.event(BuiltInRegistries.{reg})")),
                            plan.includes(&format!("content.sync_{feature}_{kind}"))
                        );
                    }
                }
                if let Some(index) = native.find("ContentMobs.install();") {
                    assert!(native.find("ContentSync.install();").unwrap() < index);
                }
            }
            assert_eq!(
                native.contains("boolean inTag("),
                plan.includes("content.tag_access")
            );
            for kind in [
                "item",
                "block",
                "fluid",
                "entity_type",
                "biome",
                "enchantment",
                "potion",
                "structure",
            ] {
                let field = format!(
                    "matchesTag(access.lookupOrThrow(net.minecraft.core.registries.Registries.{})",
                    kind.to_ascii_uppercase()
                );
                assert_eq!(
                    native.contains(&field),
                    plan.includes(&format!("content.tag_{kind}"))
                );
            }
            assert_eq!(
                native.contains("getResourceStack("),
                plan.includes("content.server_data")
            );
            let rules = plan.includes("content.rules");
            let source = pkg.join("ContentRules.java");
            assert_eq!(source.exists(), rules);
            if rules {
                let java = std::fs::read_to_string(source)?;
                assert!(!java.contains("net.minecraft.client.") && !java.contains("@ID@"));
                let native = super::super::bridge(&m, &[], &plan)?;
                for (key, method, exposed) in [
                    ("content.rule_read", "getGameRules().get(", "ruleRead("),
                    ("content.rules.set.v1", "getGameRules().set(", "ruleWrite("),
                ] {
                    assert_eq!(java.contains(method), plan.includes(key));
                    assert_eq!(native.contains(exposed), plan.includes(key));
                }
                assert_eq!(
                    java.contains("ruleChanged("),
                    plan.includes("content.rule_change")
                );
            }
            let definitions = pkg.join("ContentMenus.java");
            assert_eq!(definitions.exists(), menus);
            assert_eq!(pkg.join("ContentMenuScreens.java").exists(), menus);
            if menus {
                assert!(super::super::needs_netty(&plan));
                let source = std::fs::read_to_string(definitions)?;
                assert!(!source.contains("net.minecraft.client.") && !source.contains("@ID@"));
                assert_eq!(
                    source.contains("player.openMenu("),
                    plan.includes("content.menus.open.v1")
                );
                assert_eq!(
                    source.contains("static long payload("),
                    plan.includes("content.menu_payload")
                );
                assert_eq!(
                    source.contains("static ItemStack stack("),
                    plan.includes("content.menu_slot")
                );
                let native = super::super::bridge(&m, &[], &plan)?;
                assert_eq!(
                    native.contains("stackData(stack)"),
                    plan.includes("content.menu_slot")
                );
                assert_eq!(
                    native.contains("ContentMenus.open("),
                    plan.includes("content.menus.open.v1")
                );
                assert_eq!(
                    native.contains("ContentMenus.payload("),
                    plan.includes("content.menu_payload")
                );
                assert_eq!(
                    native.contains("ContentMenus.stack("),
                    plan.includes("content.menu_slot")
                );
            }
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
            let base = plan.includes("content.attributes.base.v1");
            let live = plan.includes("content.attribute_instances");
            assert_eq!(pkg.join("AttributeEvents.java").exists(), base || live);
            if base || live {
                let source = std::fs::read_to_string(pkg.join("AttributeEvents.java"))?;
                assert_eq!(source.contains("context.modify("), base);
                assert_eq!(
                    source.contains("instance.addTransientModifier("),
                    plan.includes("content.attributes.transient.v1")
                );
                assert_eq!(
                    source.contains("instance.removeModifier("),
                    plan.includes("content.attributes.remove.v1")
                );
                assert_eq!(
                    source.contains("ContentAttributes.intrinsic"),
                    plan.includes("content.attributes.remove.v1")
                        && plan.includes("content.mob_attributes")
                );
            }
            let attributes = plan.includes("content.mob_attributes");
            let goals = plan.includes("content.mob_goals");
            assert_eq!(pkg.join("ContentAttributes.java").exists(), attributes);
            assert_eq!(pkg.join("ContentGoals.java").exists(), goals);
            let data = pkg.join("ContentBlockEntity.java");
            assert_eq!(data.exists(), plan.includes("content.block_entity"));
            if data.exists() {
                let source = std::fs::read_to_string(data)?;
                for api in [
                    "RenderDataBlockEntity",
                    "getRenderData()",
                    "getUpdatePacket()",
                    "RustFabricRender",
                ] {
                    assert_eq!(source.contains(api), plan.includes("content.render_data"));
                }
                assert_eq!(
                    source.contains("ContentApi.tickBlock("),
                    plan.includes("content.block_tick")
                );
                assert_eq!(
                    source.contains("ContentBlocks.interact("),
                    plan.includes("content.block_use")
                );
            }
            let switch = plan.includes("content.blocks.switch.v1");
            assert_eq!(pkg.join("ContentSwitch.java").exists(), switch);
            let blocks = plan.includes("content.blocks");
            assert_eq!(pkg.join("ContentBlocks.java").exists(), blocks);
            if blocks {
                let source = std::fs::read_to_string(pkg.join("ContentBlocks.java"))?;
                assert_eq!(
                    source.contains("ContentApi.useBlock("),
                    plan.includes("content.block_use")
                );
                assert_eq!(source.contains("new ContentSwitch("), switch);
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
                    + 2 * usize::from(liquids)
                    + usize::from(containers)
                    + usize::from(tank)
                    + usize::from(plan.includes("content.item_store"))
                    + usize::from(plan.includes("content.resource_tank"))
                    + usize::from(plan.includes("content.resource_lookup"))
                    + usize::from(plan.includes("content.providers"))
                    + usize::from(components)
                    + usize::from(features)
                    + usize::from(protocols)
                    + usize::from(attachments)
                    + usize::from(rules)
                    + usize::from(plan.includes("content.registry_sync"))
                    + 2 * usize::from(menus)
                    + usize::from(blocks)
                    + usize::from(switch)
                    + usize::from(plan.includes("content.block_entity"))
                    + usize::from(mobs)
                    + usize::from(base || live)
                    + usize::from(attributes)
                    + usize::from(goals)
                    + usize::from(spawn)
                    + 2 * usize::from(render)
                    + usize::from(plan.includes("content.registry_tables"))
                    + usize::from(plan.includes("content.creative_tabs"))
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
                    source.contains("FoodProperties.Builder"),
                    plan.includes("content.food")
                );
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
                    plan.includes("content.creative") && !combined
                );
                assert_eq!(source.contains("ContentTabs.install(groups);"), combined);
            }
        }
        Ok(())
    }
}
