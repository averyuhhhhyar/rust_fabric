// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.blocks;

import com.sk89q.jnbt.CompoundTag;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.world.NbtValued;
import com.sk89q.worldedit.world.item.ItemType;
import java.util.Objects;
import org.enginehub.linbus.format.snbt.LinStringIO;
import org.enginehub.linbus.tree.LinCompoundTag;

public class BaseItem implements NbtValued {
    private ItemType itemType;
    private LazyReference<LinCompoundTag> nbtData;

    public BaseItem(ItemType type) { itemType = Objects.requireNonNull(type); }

    @Deprecated
    public BaseItem(ItemType type, CompoundTag tag) {
        this(type, tag == null ? null : LazyReference.from(tag::toLinTag));
    }

    public BaseItem(ItemType type, LazyReference<LinCompoundTag> reference) {
        this(type);
        nbtData = reference;
    }

    public ItemType getType() { return itemType; }
    public void setType(ItemType type) { itemType = type; }

    @Override
    public LazyReference<LinCompoundTag> getNbtReference() { return nbtData; }

    @Override
    public void setNbtReference(LazyReference<LinCompoundTag> reference) { nbtData = reference; }

    @Override
    public String toString() {
        String suffix = nbtData == null ? "" : LinStringIO.writeToString(nbtData.getValue());
        return getType().id() + suffix;
    }
}
