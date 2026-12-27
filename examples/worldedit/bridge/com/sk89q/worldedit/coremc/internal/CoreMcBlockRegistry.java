// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.registry.BlockMaterial;
import com.sk89q.worldedit.world.registry.BlockRegistry;
import java.util.Map;
import java.util.OptionalInt;
import java.util.TreeMap;
import java.util.concurrent.ConcurrentHashMap;
import net.minecraft.world.level.block.Block;

public final class CoreMcBlockRegistry implements BlockRegistry {
    private final CoreMcPlatform platform;
    private final Map<net.minecraft.world.level.block.state.BlockState, BlockMaterial> materials =
        new ConcurrentHashMap<>();

    public CoreMcBlockRegistry(CoreMcPlatform platform) { this.platform = platform; }

    @Override
    public Component getRichName(BlockType type) {
        return TranslatableComponent.of(platform.getAdapter().toNativeBlock(type).getDescriptionId());
    }

    @Override
    public BlockMaterial getMaterial(BlockType type) {
        var source = platform.getAdapter().toNativeBlock(type).defaultBlockState();
        return materials.computeIfAbsent(source, CoreMcBlockMaterial::new);
    }

    @Override
    public Map<String, ? extends Property<?>> getProperties(BlockType type) {
        var source = platform.getAdapter().toNativeBlock(type).defaultBlockState();
        var converter = platform.getTransmogrifier();
        var result = new TreeMap<String, Property<?>>();
        for (var key : source.getProperties()) {
            result.put(key.getName(), converter.transmogToWorldEditProperty(key));
        }
        return result;
    }

    @Override
    public OptionalInt getInternalBlockStateId(BlockState state) {
        return OptionalInt.of(Block.getId(platform.getAdapter().toNativeBlockState(state)));
    }
}
