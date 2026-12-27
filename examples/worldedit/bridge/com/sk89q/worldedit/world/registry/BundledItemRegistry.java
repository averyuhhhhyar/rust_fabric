// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.registry;

import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.item.ItemType;

@Deprecated(forRemoval = true)
@SuppressWarnings({"deprecation", "removal"})
public class BundledItemRegistry implements ItemRegistry {
    @Override
    public Component getRichName(ItemType type) {
        var entry = BundledItemData.getInstance().findById(type.id());
        return entry == null || entry.localizedName.equals("Air")
            ? TranslatableComponent.of(BundledRegistries.translationKey("item", type.id()))
            : TextComponent.of(entry.localizedName);
    }

    @Deprecated
    @Override
    public String getName(ItemType type) {
        var entry = BundledItemData.getInstance().findById(type.id());
        if (entry == null) return null;
        String id = type.id();
        return entry.localizedName.equals("Air") ? id.substring(id.indexOf(':') + 1) : entry.localizedName;
    }

    @Deprecated(forRemoval = true)
    @Override
    public ItemMaterial getMaterial(ItemType type) {
        return new PassthroughItemMaterial(BundledItemData.getInstance().getMaterialById(type.id()));
    }
}
