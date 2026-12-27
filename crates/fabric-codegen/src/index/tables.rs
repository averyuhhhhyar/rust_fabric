//! Typed content registrations that do not themselves add event listeners to the catalog.
use super::ApiEntry;

pub(super) fn append(mut add: impl FnMut(ApiEntry)) {
    for (key, rust, java) in [
        (
            "content.hero_gift",
            "VillagerProfessionKey::hero_gift(LootTableKey) -> Result<VillagerProfessionKey, RegistrationError>",
            "VillagerInteractionRegistries.registerGiftLootTable",
        ),
        (
            "content.game_event",
            "GameEventKey::register(u8, Option<u8>) -> Result<GameEventKey, RegistrationError>",
            "VibrationFrequencyRegistry.register",
        ),
        (
            "content.fire_odds",
            "BlockKey::flammable(u8, u8) -> Result<BlockKey, RegistrationError>",
            "FlammableBlockRegistry.add",
        ),
        (
            "content.dynamic_path",
            "BlockKey::dynamic_land_path(fn(tables::LandPathQuery) -> Option<tables::LandPath>) -> Result<BlockKey, RegistrationError>",
            "LandPathTypeRegistry.registerDynamic",
        ),
        (
            "content.land_path",
            "BlockKey::land_path(Option<tables::LandPath>, Option<tables::LandPath>) -> Result<BlockKey, RegistrationError>",
            "LandPathTypeRegistry.register",
        ),
        (
            "content.oxidation",
            "BlockKey::oxidizes_to(BlockKey) -> Result<BlockKey, RegistrationError>",
            "OxidizableBlocksRegistry.registerNextStage",
        ),
        (
            "content.waxing",
            "BlockKey::waxable_as(BlockKey) -> Result<BlockKey, RegistrationError>",
            "OxidizableBlocksRegistry.registerWaxable",
        ),
        (
            "content.farmer_compost",
            "ItemKey::villager_compostable() -> Result<ItemKey, RegistrationError>",
            "VillagerInteractionRegistries.registerCompostable",
        ),
    ] {
        add(ApiEntry {
            key: key.into(),
            rust: format!("fabric::content::{rust}"),
            java: format!("net.fabricmc.fabric.api.registry.{java}"),
            module: "fabric-content-registries-v0".into(),
            behavior: None,
        });
    }
    add(ApiEntry{
        key:"content.game_event.emit.v1".into(),
        rust:"fabric::content::GameEventKey::emit(&impl lookup::LookupLevel, BlockPos) -> Result<bool> [write]".into(),
        java:"net.minecraft.world.level.LevelAccessor.gameEvent".into(),
        module:"minecraft".into(),
        behavior:None,
    });
    add(ApiEntry {
        key: "content.weathering".into(),
        rust: "fabric::content::Block::weathering(tables::CopperAge) -> Block".into(),
        java: "net.minecraft.world.level.block.WeatheringCopperFullBlock".into(),
        module: "minecraft".into(),
        behavior: None,
    });
    for (key, rust, java) in [
        (
            "content.tab_create",
            "register(&str, ItemKey)",
            "FabricCreativeModeTab.builder",
        ),
        (
            "content.tab_edit",
            "append(&[ItemKey])",
            "FabricCreativeModeTabOutput.accept",
        ),
        (
            "content.tab_edit",
            "modify(TabPlacement, TabVisibility, &[ItemKey])",
            "FabricCreativeModeTabOutput",
        ),
    ] {
        add(ApiEntry {
            key: key.into(),
            rust: format!(
                "fabric::content::CreativeTab::{rust} -> Result<CreativeTab, RegistrationError>"
            ),
            java: format!("net.fabricmc.fabric.api.creativetab.v1.{java}"),
            module: "fabric-creative-tab-api-v1".into(),
            behavior: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::lookup;

    #[test]
    fn typed_content_entries_have_both_lookup_directions() {
        for (name, key, java) in [
            (
                "VillagerProfessionKey::hero_gift",
                "content.hero_gift",
                "VillagerInteractionRegistries.registerGiftLootTable",
            ),
            (
                "GameEventKey::register",
                "content.game_event",
                "VibrationFrequencyRegistry.register",
            ),
            (
                "GameEventKey::emit",
                "content.game_event.emit.v1",
                "LevelAccessor.gameEvent",
            ),
            (
                "BlockKey::flammable",
                "content.fire_odds",
                "FlammableBlockRegistry.add",
            ),
            (
                "BlockKey::dynamic_land_path",
                "content.dynamic_path",
                "LandPathTypeRegistry.registerDynamic",
            ),
            (
                "BlockKey::land_path",
                "content.land_path",
                "LandPathTypeRegistry.register",
            ),
            (
                "BlockKey::oxidizes_to",
                "content.oxidation",
                "OxidizableBlocksRegistry.registerNextStage",
            ),
            (
                "BlockKey::waxable_as",
                "content.waxing",
                "OxidizableBlocksRegistry.registerWaxable",
            ),
            (
                "ItemKey::villager_compostable",
                "content.farmer_compost",
                "VillagerInteractionRegistries.registerCompostable",
            ),
            (
                "Block::weathering",
                "content.weathering",
                "WeatheringCopperFullBlock",
            ),
            (
                "CreativeTab::register",
                "content.tab_create",
                "FabricCreativeModeTab.builder",
            ),
            (
                "CreativeTab::append",
                "content.tab_edit",
                "FabricCreativeModeTabOutput.accept",
            ),
            (
                "CreativeTab::modify",
                "content.tab_edit",
                "FabricCreativeModeTabOutput",
            ),
        ] {
            for query in [name, java] {
                assert!(
                    lookup(query).unwrap().iter().any(|e| e.key == key
                        && e.rust.contains(name)
                        && e.java.ends_with(java)
                        && e.behavior.is_none()),
                    "{query}"
                );
            }
        }
    }
}
