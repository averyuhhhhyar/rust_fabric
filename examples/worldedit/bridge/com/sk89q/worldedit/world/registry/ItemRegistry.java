// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.registry;

import com.sk89q.worldedit.blocks.BaseItemStack;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.world.item.ItemType;

public interface ItemRegistry {
    Component getRichName(ItemType type);

    default Component getRichName(BaseItemStack stack) { return getRichName(stack.getType()); }

    @Deprecated
    default String getName(ItemType type) { return getRichName(type).toString(); }

    @Deprecated(forRemoval = true)
    @SuppressWarnings("removal")
    ItemMaterial getMaterial(ItemType type);
}
