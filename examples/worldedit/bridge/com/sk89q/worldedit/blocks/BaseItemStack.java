// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.blocks;

import com.sk89q.jnbt.CompoundTag;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.world.item.ItemType;
import org.enginehub.linbus.tree.LinCompoundTag;

public class BaseItemStack extends BaseItem {
    private int amount;

    public BaseItemStack(ItemType type) { this(type, 1); }

    public BaseItemStack(ItemType type, int amount) {
        super(type);
        this.amount = amount;
    }

    @Deprecated
    public BaseItemStack(ItemType type, CompoundTag tag, int amount) {
        super(type, tag);
        this.amount = amount;
    }

    public BaseItemStack(ItemType type, LazyReference<LinCompoundTag> reference, int amount) {
        super(type, reference);
        this.amount = amount;
    }

    public int getAmount() { return amount; }
    public void setAmount(int amount) { this.amount = amount; }

    public Component getRichName() {
        return WorldEdit.getInstance().getPlatformManager().queryCapability(Capability.GAME_HOOKS)
            .getRegistries().getItemRegistry().getRichName(this);
    }
}
