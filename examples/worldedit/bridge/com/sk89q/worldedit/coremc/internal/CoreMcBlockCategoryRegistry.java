// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.registry.BlockCategoryRegistry;
import java.util.HashSet;
import java.util.Set;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.tags.TagKey;

public final class CoreMcBlockCategoryRegistry implements BlockCategoryRegistry {
    private final CoreMcPlatform platform;

    public CoreMcBlockCategoryRegistry(CoreMcPlatform platform) { this.platform = platform; }

    @Override
    public Set<BlockType> getCategorisedByName(String category) {
        var registry = platform.serverRegistryAccess().lookupOrThrow(Registries.BLOCK);
        var key = TagKey.create(Registries.BLOCK, Identifier.parse(category));
        var result = new HashSet<BlockType>();
        registry.get(key).ifPresent(values -> values.forEach(holder ->
            result.add(platform.getAdapter().fromNativeBlock(holder.value()))));
        return result;
    }
}
