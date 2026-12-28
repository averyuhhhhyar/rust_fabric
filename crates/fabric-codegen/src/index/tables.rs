//! Typed content registrations that do not themselves add event listeners to the catalog.
use super::ApiEntry;

pub(super) fn append(mut add: impl FnMut(ApiEntry)) {
    for (key, rust, java) in [
        (
            "content.path_read",
            "tables::land_path_at(&impl lookup::LookupLevel, BlockPos, bool) -> Result<Option<tables::PathDecision>>",
            "LandPathTypeRegistry.getPathType",
        ),
        (
            "content.path_read",
            "tables::land_path_at(&impl lookup::LookupLevel, BlockPos, bool) -> Result<Option<tables::PathDecision>>",
            "LandPathTypeRegistry.getPathTypeProvider",
        ),
        (
            "content.fire_read",
            "BlockKey::fire_odds(&impl lookup::LookupLevel, Option<BlockKey>) -> Result<Option<tables::FireOdds>>",
            "FlammableBlockRegistry.getDefaultInstance",
        ),
        (
            "content.fire_read",
            "BlockKey::fire_odds(&impl lookup::LookupLevel, Option<BlockKey>) -> Result<Option<tables::FireOdds>>",
            "FlammableBlockRegistry.getInstance",
        ),
        (
            "content.fire_read",
            "BlockKey::fire_odds(&impl lookup::LookupLevel, Option<BlockKey>) -> Result<Option<tables::FireOdds>>",
            "FlammableBlockRegistry.Entry.getIgniteOdds",
        ),
        (
            "content.fire_read",
            "BlockKey::fire_odds(&impl lookup::LookupLevel, Option<BlockKey>) -> Result<Option<tables::FireOdds>>",
            "FlammableBlockRegistry.Entry.getBurnOdds",
        ),
        (
            "content.static_path",
            "BlockKey::static_land_path(impl Fn(tables::StaticPathQuery) -> Option<tables::LandPath>) -> Result<BlockKey, RegistrationError>",
            "LandPathTypeRegistry.register",
        ),
        (
            "content.copper_collection",
            "tables::CopperStages::register_weathering(CopperStages) -> Result<(), RegistrationError>",
            "OxidizableBlocksRegistry.registerWeatheringCopperBlocks",
        ),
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
            "content.flame_block",
            "FireKey::set_block(BlockKey, u8, u8) -> Result<(), RegistrationError>",
            "FlammableBlockRegistry.getInstance",
        ),
        (
            "content.flame_tag",
            "FireKey::set_tag(&tags::TagKey<registry::Block>, u8, u8) -> Result<(), RegistrationError>",
            "FlammableBlockRegistry.getInstance",
        ),
        (
            "content.fire_tag",
            "tags::TagKey<registry::Block>::flammable(u8, u8) -> Result<(), RegistrationError>",
            "FlammableBlockRegistry.add",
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
        key: "content.fire_block".into(),
        rust:
            "fabric::content::BlockKey::register_fire(Block) -> Result<FireKey, RegistrationError>"
                .into(),
        java: "net.minecraft.world.level.block.FireBlock".into(),
        module: "minecraft".into(),
        behavior: None,
    });
    for (key, rust, java, module) in [
        (
            "content.sound",
            "SoundKey::register(Option<f32>) -> Result<SoundKey, RegistrationError>",
            "net.minecraft.sounds.SoundEvent",
            "minecraft",
        ),
        (
            "client.sound.play.v1",
            "SoundKey::play_ui(&Minecraft, sound::Playback) -> Result<sound::PlayResult> [write]",
            "net.minecraft.client.sounds.SoundManager.play",
            "minecraft",
        ),
        (
            "client.sound.play.v1",
            "sound::Playback::stream_from(SoundKey) -> sound::Playback",
            "net.fabricmc.fabric.api.client.sound.v1.FabricSoundInstance.getAudioStream",
            "fabric-sound-api-v1",
        ),
        (
            "client.sound.play.v1",
            "sound::Playback::stream_from(SoundKey) -> sound::Playback",
            "net.fabricmc.fabric.api.client.sound.v1.FabricSoundInstance.EMPTY_SOUND",
            "fabric-sound-api-v1",
        ),
    ] {
        add(ApiEntry {
            key: key.into(),
            rust: format!("fabric::content::{rust}"),
            java: java.into(),
            module: module.into(),
            behavior: None,
        });
    }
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
                "tables::land_path_at",
                "content.path_read",
                "LandPathTypeRegistry.getPathType",
            ),
            (
                "tables::land_path_at",
                "content.path_read",
                "LandPathTypeRegistry.getPathTypeProvider",
            ),
            (
                "BlockKey::fire_odds",
                "content.fire_read",
                "FlammableBlockRegistry.getDefaultInstance",
            ),
            (
                "BlockKey::fire_odds",
                "content.fire_read",
                "FlammableBlockRegistry.getInstance",
            ),
            (
                "BlockKey::fire_odds",
                "content.fire_read",
                "FlammableBlockRegistry.Entry.getIgniteOdds",
            ),
            (
                "BlockKey::fire_odds",
                "content.fire_read",
                "FlammableBlockRegistry.Entry.getBurnOdds",
            ),
            (
                "BlockKey::static_land_path",
                "content.static_path",
                "LandPathTypeRegistry.register",
            ),
            (
                "CopperStages::register_weathering",
                "content.copper_collection",
                "OxidizableBlocksRegistry.registerWeatheringCopperBlocks",
            ),
            ("SoundKey::register", "content.sound", "sounds.SoundEvent"),
            (
                "SoundKey::play_ui",
                "client.sound.play.v1",
                "SoundManager.play",
            ),
            (
                "Playback::stream_from",
                "client.sound.play.v1",
                "FabricSoundInstance.getAudioStream",
            ),
            (
                "Playback::stream_from",
                "client.sound.play.v1",
                "FabricSoundInstance.EMPTY_SOUND",
            ),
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
            ("BlockKey::register_fire", "content.fire_block", "FireBlock"),
            (
                "FireKey::set_block",
                "content.flame_block",
                "FlammableBlockRegistry.getInstance",
            ),
            (
                "FireKey::set_tag",
                "content.flame_tag",
                "FlammableBlockRegistry.getInstance",
            ),
            (
                "TagKey<registry::Block>::flammable",
                "content.fire_tag",
                "FlammableBlockRegistry.add",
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
