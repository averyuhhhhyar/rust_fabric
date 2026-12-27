// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.item;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.registry.Keyed;
import com.sk89q.worldedit.registry.NamespacedRegistry;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.block.BlockTypes;
import com.sk89q.worldedit.world.registry.ItemMaterial;
import com.sk89q.worldedit.world.registry.ItemRegistry;

public class ItemType implements Keyed {
    public static final NamespacedRegistry<ItemType> REGISTRY =
        new NamespacedRegistry<>("item type", "item_type", "minecraft", true);

    private final String id;
    @SuppressWarnings({"this-escape", "removal"})
    private final LazyReference<ItemMaterial> material = LazyReference.from(() -> registry().getMaterial(this));
    @SuppressWarnings("this-escape")
    private final LazyReference<Component> richName = LazyReference.from(() -> registry().getRichName(this));
    @SuppressWarnings({"this-escape", "deprecation"})
    private final LazyReference<String> name = LazyReference.from(() -> {
        String text = registry().getName(this);
        return text == null || text.isEmpty() ? id() : text;
    });

    public ItemType(String id) { this.id = id.contains(":") ? id : "minecraft:" + id; }

    private static ItemRegistry registry() {
        return WorldEdit.getInstance().getPlatformManager().queryCapability(Capability.GAME_HOOKS)
            .getRegistries().getItemRegistry();
    }

    @Override
    public String id() { return id; }

    public Component getRichName() { return richName.getValue(); }

    @Deprecated
    public String getName() { return name.getValue(); }

    @Deprecated(forRemoval = true)
    @SuppressWarnings("removal")
    public ItemMaterial getMaterial() { return material.getValue(); }

    public boolean hasBlockType() { return getBlockType() != null; }

    public BlockType getBlockType() { return BlockTypes.get(id); }

    @Override
    public String toString() { return id(); }

    @Override
    public boolean equals(Object other) { return other instanceof ItemType item && id.equals(item.id); }

    @Override
    public int hashCode() { return id.hashCode(); }
}
