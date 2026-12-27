package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.registry.CommonRegistries;
import com.sk89q.worldedit.registry.Registries;
import com.sk89q.worldedit.registry.Registry;
import com.sk89q.worldedit.world.biome.BiomeCategories;
import com.sk89q.worldedit.world.biome.BiomeCategory;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BlockCategory;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.entity.EntityType;
import com.sk89q.worldedit.world.fluid.FluidCategory;
import com.sk89q.worldedit.world.fluid.FluidType;
import com.sk89q.worldedit.world.gamemode.GameMode;
import com.sk89q.worldedit.world.gamemode.GameModes;
import com.sk89q.worldedit.world.generation.ConfiguredFeatureType;
import com.sk89q.worldedit.world.generation.StructureType;
import com.sk89q.worldedit.world.generation.TreeType;
import com.sk89q.worldedit.world.generation.WorldEditTreeTypes;
import com.sk89q.worldedit.world.item.ItemCategory;
import com.sk89q.worldedit.world.item.ItemType;
import com.sk89q.worldedit.world.weather.WeatherType;
import com.sk89q.worldedit.world.weather.WeatherTypes;
import java.util.Set;
import java.util.TreeSet;

/** Plugin-facing registry discovery, registration and lazy category reload in a fresh JVM. */
public final class CommonRegistryChecks {
    public static void main(String[] args) throws IllegalAccessException {
        var existing = new TreeType("worldedit:random");
        TreeType.REGISTRY.register(existing.id(), existing);
        CommonRegistries.init();
        CommonRegistries.init();
        var known = Set.of(Registry.REGISTRY, BlockType.REGISTRY, BlockCategory.REGISTRY, ItemType.REGISTRY,
            ItemCategory.REGISTRY, GameMode.REGISTRY, WeatherType.REGISTRY, BiomeType.REGISTRY,
            BiomeCategory.REGISTRY, EntityType.REGISTRY, FluidType.REGISTRY, FluidCategory.REGISTRY,
            ConfiguredFeatureType.REGISTRY, StructureType.REGISTRY, TreeType.REGISTRY);
        assert Set.copyOf(Registries.REGISTRY.values()).equals(known);
        for (var table : known) assert Registries.get(table.id()) == table;
        assert Registries.get("other") == null;
        System.out.println("RF_RESULT registries " + new TreeSet<>(Registries.REGISTRY.keySet()));

        assert Registries.GAME_MODE.get("survival") == GameModes.SURVIVAL;
        assert Registries.WEATHER_TYPE.get("rain") == WeatherTypes.RAIN;
        assert Registries.TREE_TYPE.get(existing.id()) == existing;
        assert Registries.TREE_TYPE.get("worldedit:pine") == WorldEditTreeTypes.PINE;
        TreeType.REGISTRY.clear();
        CommonRegistries.init();
        assert Registries.TREE_TYPE.get(existing.id()) == WorldEditTreeTypes.RANDOM;
        System.out.println("RF_RESULT trees " + new TreeSet<>(TreeType.REGISTRY.keySet()));

        var fluid = new FluidType("minecraft:custom_water");
        Registries.FLUID_TYPE.register(fluid.id(), fluid);
        assert Registries.FLUID_TYPE.get("custom_water") == fluid;
        assert fluid.equals(new FluidType(fluid.id()));
        var category = new FluidCategory("plugin:tag");
        Registries.FLUID_CATEGORY.register(category.id(), category);
        assert category.getAll().isEmpty();
        category.getAll().add(fluid);
        assert FluidCategory.REGISTRY.get(category.id()).contains(fluid);
        category.invalidateCache();
        assert !category.contains(fluid);
        System.out.println("RF_RESULT fluids " + fluid + " " + category);

        var structure = new StructureType("plugin:gate");
        var feature = new ConfiguredFeatureType("plugin:thorn");
        Registries.STRUCTURE_TYPE.register(structure.id(), structure);
        Registries.CONFIGURED_FEATURE_TYPE.register(feature.id(), feature);
        assert StructureType.REGISTRY.get(structure.id()) == structure;
        assert ConfiguredFeatureType.REGISTRY.get(feature.id()) == feature;
        System.out.println("RF_RESULT placement " + structure + " " + feature);

        int[] loads = {0};
        var first = new BiomeType("plugin:one");
        var second = new BiomeType("plugin:two");
        var biomes = new BiomeCategory("minecraft:is_ocean", () -> Set.of(++loads[0] == 1 ? first : second));
        BiomeCategory.REGISTRY.register(biomes.id(), biomes);
        var instance = WorldEdit.getInstance();
        instance.getEventBus().post(new PlatformsRegisteredEvent());
        assert instance.getPlatformManager().isInitialized();
        assert BiomeCategories.IS_OCEAN == biomes && BiomeCategories.get("is_ocean") == biomes;
        var entries = new TreeSet<String>();
        for (var field : BiomeCategories.class.getFields()) {
            var entry = (BiomeCategory) field.get(null);
            assert entries.add(field.getName() + "=" + entry.id() + ":" + field.isAnnotationPresent(Deprecated.class));
        }
        assert entries.size() == 94;
        var detached = BiomeCategories.get("plugin:missing");
        assert detached != BiomeCategories.get("plugin:missing") && detached.getAll().isEmpty();
        assert BiomeCategory.REGISTRY.get(detached.id()) == null;
        assert loads[0] == 0 && biomes.contains(first);
        var live = biomes.getAll();
        assert loads[0] == 1;
        biomes.invalidateCache();
        assert live.isEmpty() && biomes.getAll() == live && live.equals(Set.of(second));
        assert loads[0] == 2 && new BiomeCategory("plugin:empty").getAll().isEmpty();
        System.out.println("RF_RESULT biomes " + live + " " + loads[0] + " " + entries);
    }
}
