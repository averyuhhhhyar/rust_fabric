// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.blocks;

import com.sk89q.jnbt.CompoundTag;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import org.enginehub.linbus.tree.LinCompoundTag;

/** Re-read mutable legacy fields each time a reference is requested. */
@Deprecated
public class LegacyBaseBlockWrapper extends BaseBlock {
    protected LegacyBaseBlockWrapper(BlockState state) { super(state); }

    @Override
    public LazyReference<LinCompoundTag> getNbtReference() {
        var snapshot = getNbtData();
        return snapshot == null ? null : LazyReference.from(snapshot::toLinTag);
    }

    @Override
    public void setNbtReference(LazyReference<LinCompoundTag> reference) {
        setNbtData(reference == null ? null : new CompoundTag(reference.getValue()));
    }

    final void requireType(CompoundTag tag) {
        if (!getNbtId().equals(tag.getString("id"))) {
            throw new RuntimeException("'" + getNbtId() + "' tile entity expected");
        }
    }
}
