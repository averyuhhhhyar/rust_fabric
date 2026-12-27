// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.validation;

import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.AbstractDelegateExtent;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BlockStateHolder;

/** Count finite write attempts before the mask, including failures and repeated points. */
public class BlockChangeLimiter extends AbstractDelegateExtent {
    private int limit;
    private int count;

    @SuppressWarnings("this-escape")
    public BlockChangeLimiter(Extent extent, int limit) {
        super(extent);
        setLimit(limit);
    }

    public int getLimit() { return limit; }
    public int getCount() { return count; }

    public void setLimit(int limit) {
        if (limit < -1) throw new IllegalArgumentException("limit >= -1 required");
        this.limit = limit;
    }

    @Override public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 p, B block)
            throws WorldEditException {
        if (limit >= 0) {
            if (count >= limit) throw new MaxChangedBlocksException(limit);
            count++;
        }
        return super.setBlock(p, block);
    }
}
