// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.sk89q.worldedit.registry.CommonRegistries;
import com.sk89q.worldedit.registry.Keyed;
import com.sk89q.worldedit.registry.NamespacedRegistry;
import com.sk89q.worldedit.world.biome.BiomeCategory;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BlockCategory;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.entity.EntityType;
import com.sk89q.worldedit.world.generation.ConfiguredFeatureType;
import com.sk89q.worldedit.world.generation.StructureType;
import com.sk89q.worldedit.world.generation.TreeType;
import com.sk89q.worldedit.world.item.ItemCategory;
import com.sk89q.worldedit.world.item.ItemType;
import com.sk89q.worldedit.world.registry.BiomeRegistry;
import com.sk89q.worldedit.world.registry.BlockCategoryRegistry;
import com.sk89q.worldedit.world.registry.BlockRegistry;
import com.sk89q.worldedit.world.registry.BundledRegistries;
import com.sk89q.worldedit.world.registry.ItemCategoryRegistry;
import com.sk89q.worldedit.world.registry.ItemRegistry;
import dev.rustfabric.worldedit.FeaturePlacement;
import java.util.HashSet;
import java.util.Set;
import java.util.function.Function;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.tags.TagKey;

/** Fabric's server registries remain authoritative, including entries supplied by other mods. */
public final class CoreMcRegistries extends BundledRegistries {
    private final CoreMcPlatform platform;
    private final BlockRegistry blocks;
    private final ItemRegistry items;
    private final BiomeRegistry biomes = new CoreMcBiomeRegistry();
    private final BlockCategoryRegistry blockTags;
    private final ItemCategoryRegistry itemTags;

    public CoreMcRegistries(CoreMcPlatform platform) {
        this.platform = platform;
        blocks = new CoreMcBlockRegistry(platform);
        items = new CoreMcItemRegistry(platform);
        blockTags = new CoreMcBlockCategoryRegistry(platform);
        itemTags = new CoreMcItemCategoryRegistry(platform);
    }

    @Override public BlockRegistry getBlockRegistry() { return blocks; }
    @Override public ItemRegistry getItemRegistry() { return items; }
    @Override public BiomeRegistry getBiomeRegistry() { return biomes; }
    @Override public BlockCategoryRegistry getBlockCategoryRegistry() { return blockTags; }
    @Override public ItemCategoryRegistry getItemCategoryRegistry() { return itemTags; }

    private static <T extends Keyed> void add(NamespacedRegistry<T> types, Identifier id, Function<String,T> make) {
        String key = id.toString();
        if (types.get(key) == null) types.register(key, make.apply(key));
    }

    private BlockState defaultState(BlockState first) {
        var adapter = platform.getAdapter();
        var block = adapter.toNativeBlock(first.getBlockType());
        return adapter.fromNativeBlockState(block.defaultBlockState());
    }

    /** Called on the server thread after platform selection, before resolving static type aliases. */
    public void registerTypes() {
        var access = platform.serverRegistryAccess();
        // Do not enumerate states here. Keep the platform, never a level or a server, in the default function.
        for (var id : access.lookupOrThrow(Registries.BLOCK).keySet()) {
            add(BlockType.REGISTRY, id, key -> new BlockType(key, this::defaultState));
        }
        for (var id : access.lookupOrThrow(Registries.ITEM).keySet()) add(ItemType.REGISTRY, id, ItemType::new);
        for (var id : access.lookupOrThrow(Registries.ENTITY_TYPE).keySet()) add(EntityType.REGISTRY, id, EntityType::new);
        for (var id : access.lookupOrThrow(Registries.BIOME).keySet()) add(BiomeType.REGISTRY, id, BiomeType::new);
        refreshTags();
        for (var id : access.lookupOrThrow(Registries.FEATURE).keySet()) {
            add(ConfiguredFeatureType.REGISTRY, id, ConfiguredFeatureType::new);
        }
        for (var id : access.lookupOrThrow(Registries.STRUCTURE).keySet()) {
            add(StructureType.REGISTRY, id, StructureType::new);
        }
        var placed = access.lookupOrThrow(Registries.PLACED_FEATURE);
        for (var id : placed.keySet()) {
            var feature = placed.getValue(id);
            if (feature != null && FeaturePlacement.tree(feature)) add(TreeType.REGISTRY, id, TreeType::new);
        }
        CommonRegistries.init();
    }

    public void refreshTags() {
        invalidateTags();
        var access = platform.serverRegistryAccess();
        access.lookupOrThrow(Registries.BLOCK).getTags().forEach(tag ->
            add(BlockCategory.REGISTRY, tag.key().location(), BlockCategory::new));
        access.lookupOrThrow(Registries.ITEM).getTags().forEach(tag ->
            add(ItemCategory.REGISTRY, tag.key().location(), ItemCategory::new));
        access.lookupOrThrow(Registries.BIOME).getTags().forEach(tag ->
            add(BiomeCategory.REGISTRY, tag.key().location(), key -> new BiomeCategory(key, () -> biomes(key))));
    }

    // Resolve against the current server on each lazy load. Never capture a holder or a tag across reloads.
    private Set<BiomeType> biomes(String key) {
        var registry = platform.serverRegistryAccess().lookupOrThrow(Registries.BIOME);
        var members = new HashSet<BiomeType>();
        registry.get(TagKey.create(Registries.BIOME, Identifier.parse(key))).ifPresent(values ->
            values.forEach(holder -> members.add(platform.getAdapter().fromNativeBiome(holder.value()))));
        return members;
    }

    void invalidateTags() {
        for (var tag : BlockCategory.REGISTRY) tag.invalidateCache();
        for (var tag : ItemCategory.REGISTRY) tag.invalidateCache();
        for (var tag : BiomeCategory.REGISTRY) tag.invalidateCache();
    }
}
