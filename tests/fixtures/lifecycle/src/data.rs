//! These declarations need only the vanilla recipe manager and data pack loader.
use fabric::content::{advancement, block_tag, item_tag, recipe};

#[path = "data_callbacks.rs"]
mod callbacks;

pub fn pack() {
    callbacks::register();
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
        when = NoMods("rustfabric_lifecycle"),
    );
    recipe!(
        "rustfabric_lifecycle:absent",
        ingredients = ["rustfabric_lifecycle:plain", "minecraft:stick"],
        result = "rustfabric_lifecycle:gem",
        unlock = "rustfabric_lifecycle:plain",
        when = AnyMods("rustfabric_missing_dependency"),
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
        advancement!("rustfabric_lifecycle:unreachable", criteria = { ready: Tick });
        recipe!(
            "rustfabric_lifecycle:unreachable",
            result = "rustfabric_lifecycle:plain",
            ingredients = ["minecraft:gravel"],
        );
    }
}
