// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.blocks;

import com.sk89q.jnbt.CompoundTag;
import com.sk89q.jnbt.StringTag;
import com.sk89q.worldedit.internal.util.DeprecationUtil;
import com.sk89q.worldedit.world.block.BlockState;
import java.util.Map;

@Deprecated
public class SkullBlock extends LegacyBaseBlockWrapper {
    private String owner = "";

    public SkullBlock(BlockState state) { super(state); }

    @SuppressWarnings("this-escape")
    public SkullBlock(BlockState state, String owner) {
        this(state);
        setOwner(owner);
    }

    public void setOwner(String value) { owner = value == null || value.length() > 16 ? "" : value; }
    public String getOwner() { return owner; }
    @Override @Deprecated public boolean hasNbtData() { return true; }
    @Override public String getNbtId() { return "skull"; }

    @Override
    @Deprecated
    public CompoundTag getNbtData() {
        var name = new CompoundTag(Map.of("Name", new StringTag(owner)));
        return new CompoundTag(Map.of(DeprecationUtil.getHeadOwnerKey(), name));
    }

    @Override
    @Deprecated
    public void setNbtData(CompoundTag data) {
        if (data == null) return;
        requireType(data);
        if (data.getValue().get(DeprecationUtil.getHeadOwnerKey()) instanceof CompoundTag profile) {
            setOwner(profile.getValue().get("Name").getValue().toString());
        }
    }
}
