// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.sk89q.worldedit.blocks.BaseItemStack;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.formatting.text.serializer.gson.GsonComponentSerializer;
import com.sk89q.worldedit.world.item.ItemType;
import com.sk89q.worldedit.world.registry.BundledItemRegistry;

@SuppressWarnings("removal")
public final class CoreMcItemRegistry extends BundledItemRegistry {
    private final CoreMcPlatform platform;

    public CoreMcItemRegistry(CoreMcPlatform platform) { this.platform = platform; }

    @Override
    public Component getRichName(ItemType type) {
        return TranslatableComponent.of(platform.getAdapter().toNativeItem(type).getDescriptionId());
    }

    @Override
    public Component getRichName(BaseItemStack stack) {
        var nativeName = platform.getAdapter().toNativeItemStack(stack).getItemName();
        return GsonComponentSerializer.INSTANCE.deserialize(
            ComponentConverter.Serializer.toJson(nativeName, platform.serverRegistryAccess()));
    }
}
