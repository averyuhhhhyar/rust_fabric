// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.cache;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.AbstractDelegateExtent;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockStateHolder;

/** A single edit can request the same cell for history and inventory checks. */
public class LastAccessExtentCache extends AbstractDelegateExtent {
    private BlockVector3 stateAt;
    private BlockVector3 fullAt;
    private BlockState state;
    private BaseBlock full;

    public LastAccessExtentCache(Extent extent) { super(extent); }

    @Override public BlockState getBlock(BlockVector3 p) {
        if (p.equals(stateAt)) return state;
        if (p.equals(fullAt)) return full.toImmutableState();
        state = super.getBlock(p);
        stateAt = p;
        return state;
    }

    @Override public BaseBlock getFullBlock(BlockVector3 p) {
        if (!p.equals(fullAt)) {
            full = super.getFullBlock(p);
            fullAt = p;
        }
        return full;
    }

    @Override public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 p, B block)
            throws WorldEditException {
        if (!super.setBlock(p, block)) return false;
        if (p.equals(fullAt)) full = block.toBaseBlock();
        if (p.equals(stateAt)) state = block.toImmutableState();
        return true;
    }
}
