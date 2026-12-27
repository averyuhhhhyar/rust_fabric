// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.registry;

import com.sk89q.worldedit.world.biome.BiomeCategory;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BlockCategory;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.entity.EntityType;
import com.sk89q.worldedit.world.fluid.FluidCategory;
import com.sk89q.worldedit.world.fluid.FluidType;
import com.sk89q.worldedit.world.gamemode.GameMode;
import com.sk89q.worldedit.world.generation.ConfiguredFeatureType;
import com.sk89q.worldedit.world.generation.StructureType;
import com.sk89q.worldedit.world.generation.TreeType;
import com.sk89q.worldedit.world.item.ItemCategory;
import com.sk89q.worldedit.world.item.ItemType;
import com.sk89q.worldedit.world.weather.WeatherType;

/** Public handles refer to the original registries, including entries added by other plugins. */
public class Registries {
    public static final Registry<Registry<?>> REGISTRY = expose(Registry.REGISTRY);
    public static final Registry<BlockType> BLOCK_TYPE = expose(BlockType.REGISTRY);
    public static final Registry<BlockCategory> BLOCK_CATEGORY = expose(BlockCategory.REGISTRY);
    public static final Registry<ItemType> ITEM_TYPE = expose(ItemType.REGISTRY);
    public static final Registry<ItemCategory> ITEM_CATEGORY = expose(ItemCategory.REGISTRY);
    public static final Registry<GameMode> GAME_MODE = expose(GameMode.REGISTRY);
    public static final Registry<WeatherType> WEATHER_TYPE = expose(WeatherType.REGISTRY);
    public static final Registry<BiomeType> BIOME_TYPE = expose(BiomeType.REGISTRY);
    public static final Registry<BiomeCategory> BIOME_CATEGORY = expose(BiomeCategory.REGISTRY);
    public static final Registry<EntityType> ENTITY_TYPE = expose(EntityType.REGISTRY);
    public static final Registry<FluidType> FLUID_TYPE = expose(FluidType.REGISTRY);
    public static final Registry<FluidCategory> FLUID_CATEGORY = expose(FluidCategory.REGISTRY);
    public static final Registry<ConfiguredFeatureType> CONFIGURED_FEATURE_TYPE = expose(ConfiguredFeatureType.REGISTRY);
    public static final Registry<StructureType> STRUCTURE_TYPE = expose(StructureType.REGISTRY);
    public static final Registry<TreeType> TREE_TYPE = expose(TreeType.REGISTRY);

    private Registries() {}

    private static <T extends Keyed> Registry<T> expose(Registry<T> registry) {
        Registry.REGISTRY.register(registry.id(), registry);
        return registry;
    }

    public static Registry<?> get(String id) { return REGISTRY.get(id); }
}
