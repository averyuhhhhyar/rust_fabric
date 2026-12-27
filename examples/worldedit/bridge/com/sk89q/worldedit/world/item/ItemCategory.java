// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.item;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.blocks.BaseItem;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.registry.Category;
import com.sk89q.worldedit.registry.Keyed;
import com.sk89q.worldedit.registry.NamespacedRegistry;

public class ItemCategory extends Category<ItemType> implements Keyed {
    public static final NamespacedRegistry<ItemCategory> REGISTRY =
        new NamespacedRegistry<>("item tag", "item_tag", "minecraft");

    public ItemCategory(String id) {
        super(id, () -> WorldEdit.getInstance().getPlatformManager().queryCapability(Capability.GAME_HOOKS)
            .getRegistries().getItemCategoryRegistry().getCategorisedByName(id));
    }

    public boolean contains(BaseItem stack) { return contains(stack.getType()); }
}
