// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.registry;

import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.item.ItemType;
import java.util.Map;

@Deprecated(forRemoval = true)
@SuppressWarnings("removal")
public class BundledItemRegistry implements ItemRegistry {
    private static final class Data {
        static final Map<String, BundledRegistries.Entry> ENTRIES = BundledRegistries.load("items", false);
    }

    @Override
    public Component getRichName(ItemType type) {
        var entry = Data.ENTRIES.get(type.id());
        return entry == null || "Air".equals(entry.name())
            ? TranslatableComponent.of(BundledRegistries.translationKey("item", type.id()))
            : TextComponent.of(entry.name());
    }

    @Deprecated
    @Override
    public String getName(ItemType type) {
        var entry = Data.ENTRIES.get(type.id());
        if (entry == null) return null;
        String id = type.id();
        return "Air".equals(entry.name()) ? id.substring(id.indexOf(':') + 1) : entry.name();
    }

    @Deprecated(forRemoval = true)
    @Override
    public ItemMaterial getMaterial(ItemType type) {
        var entry = Data.ENTRIES.get(type.id());
        return entry == null ? new SimpleItemMaterial(0, 0) : entry.item();
    }
}
