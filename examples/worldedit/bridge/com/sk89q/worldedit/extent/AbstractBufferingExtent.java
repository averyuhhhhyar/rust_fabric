// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.internal.util.DeprecationUtil;
import com.sk89q.worldedit.internal.util.NonAbstractForCompatibility;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import java.util.Optional;

public abstract class AbstractBufferingExtent extends AbstractDelegateExtent {
    protected AbstractBufferingExtent(Extent extent) { super(extent); }

    @Override public abstract <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 p, B block)
        throws WorldEditException;

    protected final <B extends BlockStateHolder<B>> boolean setDelegateBlock(BlockVector3 p, B block)
            throws WorldEditException {
        return super.setBlock(p, block);
    }

    @Override public BlockState getBlock(BlockVector3 point) {
        var pending = getBufferedFullBlock(point);
        return pending == null ? super.getBlock(point) : pending.toImmutableState();
    }

    @Override public BaseBlock getFullBlock(BlockVector3 point) {
        var pending = getBufferedFullBlock(point);
        return pending == null ? super.getFullBlock(point) : pending;
    }

    @Deprecated
    protected Optional<BaseBlock> getBufferedBlock(BlockVector3 point) {
        return Optional.ofNullable(getBufferedFullBlock(point));
    }

    @NonAbstractForCompatibility(delegateName = "getBufferedBlock", delegateParams = {BlockVector3.class})
    protected BaseBlock getBufferedFullBlock(BlockVector3 point) {
        DeprecationUtil.checkDelegatingOverride(getClass());
        return getBufferedBlock(point).orElse(null);
    }
}
