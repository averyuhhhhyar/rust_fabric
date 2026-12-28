//! Selected data files and biome registrations for lifecycle verification.
use fabric::content::{
    advancement, block_tag, builtin_pack, item_tag, loot_table, pack_overlays, recipe,
};

#[path = "data_callbacks.rs"]
mod callbacks;

pub fn pack() {
    fabric::content::DataGenerator::server_pack();
    callbacks::register();
    let vein = fabric::content::ore!(
        "rustfabric_lifecycle:gold_vein",
        block = "minecraft:raw_gold_block",
        replaces = "minecraft:deepslate",
        size = 12,
        attempts = 40,
        height = -57..=-56,
    )
    .expect("placed gold vein");
    let target = fabric::content::mob::Biomes::Key("minecraft:the_void");
    vein.underground_ore(target).unwrap();
    assert_eq!(
        vein.underground_ore(target),
        Err(fabric::content::RegistrationError::Duplicate)
    );
    if false {
        let _ = fabric::content::ore!(
            "rustfabric_lifecycle:dead_vein",
            block = "minecraft:raw_iron_block",
            replaces = "minecraft:stone",
            size = 1,
            attempts = 1,
            height = 0..=3,
        );
    }
    let gourds = fabric::content::surface_scatter!(
        "rustfabric_lifecycle:pumpkins",
        block = "minecraft:pumpkin",
        on = "rustfabric_lifecycle:dial",
        attempts = 16,
    )
    .expect("pumpkin scatter");
    gourds.vegetation(target).unwrap();
    fabric::content::surface_scatter!(
        "rustfabric_lifecycle:melons",
        block = "minecraft:melon",
        on = "minecraft:stone",
        attempts = 16,
    )
    .expect("different substrate")
    .vegetation(target)
    .unwrap();
    if false {
        let _ = fabric::content::surface_scatter!(
            "rustfabric_lifecycle:dead_scatter",
            block = "minecraft:hay_block",
            on = "minecraft:stone",
            attempts = 8,
        );
    }
    fabric::content::surface_scatter!(
        "rustfabric_lifecycle:hay",
        block = "minecraft:hay_block",
        on = "rustfabric_lifecycle:dial",
        attempts = 16,
    )
    .expect("different biome")
    .vegetation(fabric::content::mob::Biomes::Key("minecraft:plains"))
    .unwrap();
    let rain = fabric::content::BiomePatch::new()
        .precipitation(true)
        .temperature(1.375)
        .downfall(0.75)
        .water_color([0x25, 0x68, 0x91]);
    let rain_id = "rustfabric_lifecycle:quarry_rain";
    assert_eq!(
        fabric::content::BiomePatch::new().register(rain_id, target),
        Err(fabric::content::RegistrationError::InvalidBiomePatch)
    );
    rain.register(rain_id, target)
        .expect("targeted quarry rain");
    assert_eq!(
        rain.register(rain_id, target),
        Err(fabric::content::RegistrationError::Duplicate)
    );
    let platform =
        fabric::content::PlacedFeatureKey::parse("minecraft:void_start_platform").unwrap();
    let village = fabric::content::EntryKey::parse("minecraft:village_plains").unwrap();
    let grass = fabric::content::BiomePatch::new().grass_color([0x44, 0xab, 0x38]);
    let plains = fabric::content::mob::Biomes::Key("minecraft:plains");
    let village_plains = fabric::content::BiomeSelector::new(plains).valid_for_structure(village);
    grass
        .register("rustfabric_lifecycle:grass", village_plains)
        .unwrap();
    let void = fabric::content::BiomeSelector::new(target).has_placement(platform);
    fabric::content::BiomePatch::new()
        .foliage_color([0x28, 0x63, 0xbe])
        .register("rustfabric_lifecycle:foliage", void)
        .unwrap();
    use fabric::content::{BiomeSpawns, EntryKey, mob::MobKey};
    let spawn_id = "rustfabric_lifecycle:generation";
    assert_eq!(
        BiomeSpawns::CreatureProbability(1.0).register(spawn_id, void),
        Err(fabric::content::RegistrationError::InvalidBiomeSpawn)
    );
    BiomeSpawns::CreatureProbability(0.0625)
        .register(spawn_id, void)
        .unwrap();
    let glider = MobKey::parse("rustfabric_lifecycle:glider").unwrap();
    BiomeSpawns::Charge {
        entity: glider.into(),
        charge: 0.25,
        energy_budget: 2.5,
    }
    .register("rustfabric_lifecycle:cost", void)
    .unwrap();
    BiomeSpawns::Charge {
        entity: EntryKey::parse("rustfabric_lifecycle:missing_mob").unwrap(),
        charge: 2.0,
        energy_budget: 1.0,
    }
    .register("rustfabric_lifecycle:absent_mob", void)
    .unwrap();
    BiomeSpawns::ClearCharge(glider.into())
        .register("rustfabric_lifecycle:no_cost", plains)
        .unwrap();
    let both = void.valid_for_structure(village);
    fabric::content::BiomePatch::new()
        .grass_color([0x12, 0x34, 0xef])
        .register("rustfabric_lifecycle:not_village", both)
        .unwrap();
    fabric::content::BiomePatch::new()
        .foliage_color([0x12, 0x34, 0xef])
        .register(
            "rustfabric_lifecycle:not_void",
            village_plains.has_placement(platform),
        )
        .unwrap();
    let quarry = fabric::content::flat_dimension!(
        "rustfabric_lifecycle:quarry",
        biome = "minecraft:the_void",
        features = true,
        layers = [
            (1, "minecraft:bedrock"),
            (1, "minecraft:stone"),
            (12, "minecraft:deepslate"),
            (1, "minecraft:stone"),
            (1, "rustfabric_lifecycle:dial"),
        ],
    )
    .expect("flat dimension");
    assert_eq!(quarry.as_str(), "rustfabric_lifecycle:quarry");
    if false {
        let _ = fabric::content::flat_dimension!(
            "rustfabric_lifecycle:unreachable_level",
            biome = "minecraft:plains",
            layers = [(1, "minecraft:bedrock")],
        );
    }

    builtin_pack!("rustfabric_lifecycle:starter", DefaultEnabled);
    builtin_pack!("rustfabric_lifecycle:optional", Optional);
    builtin_pack!("rustfabric_lifecycle:required", AlwaysEnabled);
    builtin_pack!("rustfabric_lifecycle:visual_extra", Optional);
    builtin_pack!("rustfabric_lifecycle:visual_starter", DefaultEnabled);
    pack_overlays!(
        "rustfabric_lifecycle",
        "rf_active" => All(AllMods("rustfabric_lifecycle"), NoMods("rustfabric_missing_dependency")),
        "rf_disabled" => Not(AnyMods("minecraft", "rustfabric_lifecycle")),
    );
    loot_table!(
        "rustfabric_lifecycle:chests/relics",
        context = Chest,
        rolls = 2..=4,
        entries = [
            Item("rustfabric_lifecycle:gem", weight = 3, count = 2..=4),
            Item("minecraft:emerald"),
        ],
        when = AllMods("rustfabric_lifecycle"),
    );
    loot_table!(
        "rustfabric_lifecycle:bonus",
        context = Empty,
        entries = [Item("minecraft:quartz", count = 5)],
    );
    loot_table!(
        "rustfabric_lifecycle:suppressed",
        context = Empty,
        entries = [Item("minecraft:emerald")],
        when = NoMods("rustfabric_lifecycle"),
    );
    item_tag!(
        "rustfabric_lifecycle:gems",
        values = ["rustfabric_lifecycle:gem", "rustfabric_lifecycle:plain"],
    );
    block_tag!(
        "rustfabric_lifecycle:bricks",
        values = ["rustfabric_lifecycle:beacon_brick"],
    );
    recipe!(
        "rustfabric_lifecycle:make_tool",
        when = All(
            FeaturesEnabled("minecraft:vanilla"),
            TagsExist("minecraft:item", "rustfabric_lifecycle:gems"),
            RegistryContains("minecraft:item", "minecraft:stick", "rustfabric_lifecycle:gem"),
            Not(AnyMods("rustfabric_missing_dependency")),
        ),
        result = "rustfabric_lifecycle:tool",
        pattern = ["GG", " S"],
        key = {'G' => "#rustfabric_lifecycle:gems", 'S' => "minecraft:stick"},
        unlock = "rustfabric_lifecycle:gem",
    );
    recipe!(
        "rustfabric_lifecycle:press_brick",
        result = "rustfabric_lifecycle:beacon_brick",
        count = 2,
        ingredients = ["rustfabric_lifecycle:gem", "minecraft:quartz"],
    );
    recipe!(
        "rustfabric_lifecycle:smelt_gem",
        when = AnyMods("rustfabric_missing_dependency", "rustfabric_lifecycle"),
        result = "rustfabric_lifecycle:gem",
        smelting = "rustfabric_lifecycle:plain",
        experience = 0.5,
        cooking_time = 200,
    );
    recipe!(
        "rustfabric_lifecycle:cut_brick",
        result = "rustfabric_lifecycle:plain",
        stonecutting = "rustfabric_lifecycle:beacon_brick",
    );
    advancement!(
        "rustfabric_lifecycle:collector",
        parent = "minecraft:story/root",
        criteria = {
            gem: HasItem("rustfabric_lifecycle:gem"),
            alternative: HasItem("minecraft:apple"),
            permit: Impossible,
        },
        requirements = [[gem, alternative], [permit]],
        icon = "rustfabric_lifecycle:gem",
        title = "Collector", description = "Find a gem or an apple and obtain a permit",
        frame = Goal, toast = false, announce = false,
        recipes = ["rustfabric_lifecycle:press_brick"], experience = 5,
        when = AllMods("minecraft", "rustfabric_lifecycle"),
    );
    advancement!(
        "rustfabric_lifecycle:absent",
        criteria = { ready: Tick },
        when = Any(
            NoMods("rustfabric_lifecycle"),
            TagsExist("minecraft:item", "rustfabric_lifecycle:gems", "rustfabric_lifecycle:absent"),
        ),
    );
    recipe!(
        "rustfabric_lifecycle:absent",
        ingredients = ["rustfabric_lifecycle:plain", "minecraft:stick"],
        result = "rustfabric_lifecycle:gem",
        unlock = "rustfabric_lifecycle:plain",
        when = Any(
            AnyMods("rustfabric_missing_dependency"),
            RegistryContains(
                "minecraft:item",
                "minecraft:stick",
                "rustfabric_lifecycle:absent"
            ),
        ),
    );
    advancement!(
        "rustfabric_lifecycle:triggers",
        criteria = {
            ate: Consumes("minecraft:apple"),
            nether: EntersDimension("minecraft:the_nether"),
            placed: Places("#rustfabric_lifecycle:bricks"),
            defeated: Kills("rustfabric_lifecycle:glider"),
            unlocked: Unlocks("rustfabric_lifecycle:make_tool"),
            tick: Tick,
        },
        when = NoMods("rustfabric_missing_dependency"),
    );
    recipe!(
        "rustfabric_lifecycle:recondition",
        result = "rustfabric_lifecycle:tool",
        ingredients = [
            Components("rustfabric_lifecycle:tool", damage = 1, max_damage = 300),
            Except(
                AnyOf("#rustfabric_lifecycle:gems", "minecraft:emerald"),
                "rustfabric_lifecycle:plain"
            ),
        ],
    );
    recipe!(
        "rustfabric_lifecycle:chiseling",
        result = "minecraft:quartz",
        pattern = ["GX"],
        key = {
            'G' => AllOf("#rustfabric_lifecycle:gems", "rustfabric_lifecycle:gem"),
            'X' => AnyOf("minecraft:amethyst_shard", "minecraft:flint"),
        },
    );
    if false {
        builtin_pack!("rustfabric_lifecycle:unreachable", Optional);
        loot_table!(
            "rustfabric_lifecycle:unreachable",
            context = Empty,
            entries = [Item("minecraft:emerald")],
        );
        advancement!("rustfabric_lifecycle:unreachable", criteria = { ready: Tick });
        recipe!(
            "rustfabric_lifecycle:unreachable",
            result = "rustfabric_lifecycle:plain",
            ingredients = ["minecraft:gravel"],
        );
    }
}
