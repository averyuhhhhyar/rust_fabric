// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.sk89q.worldedit.world.item.ItemType;
import com.sk89q.worldedit.world.registry.ItemCategoryRegistry;
import java.util.HashSet;
import java.util.Set;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.tags.TagKey;

public final class CoreMcItemCategoryRegistry implements ItemCategoryRegistry {
    private final CoreMcPlatform platform;

    public CoreMcItemCategoryRegistry(CoreMcPlatform platform) { this.platform = platform; }

    @Override
    public Set<ItemType> getCategorisedByName(String category) {
        var registry = platform.serverRegistryAccess().lookupOrThrow(Registries.ITEM);
        var key = TagKey.create(Registries.ITEM, Identifier.parse(category));
        var result = new HashSet<ItemType>();
        registry.get(key).ifPresent(values -> values.forEach(holder ->
            result.add(platform.getAdapter().fromNativeItem(holder.value()))));
        return result;
    }
}
