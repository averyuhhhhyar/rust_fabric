// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.buffer.internal;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.AbstractBufferingExtent;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.function.operation.RunContext;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.collection.BlockMap;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockStateHolder;

/** Keep the last value for each position. Commit in WorldEdit's BlockMap order. */
public class BatchingExtent extends AbstractBufferingExtent {
    private final BlockMap<BaseBlock> blocks = BlockMap.createForBaseBlock();
    private boolean enabled;

    public BatchingExtent(Extent extent) { this(extent, true); }

    public BatchingExtent(Extent extent, boolean enabled) {
        super(extent);
        this.enabled = enabled;
    }

    public boolean isEnabled() { return enabled; }
    public void setEnabled(boolean enabled) { this.enabled = enabled; }
    public boolean commitRequired() { return enabled; }

    @Override public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 p, B block)
            throws WorldEditException {
        if (!enabled) return setDelegateBlock(p, block);
        blocks.put(p, block.toBaseBlock());
        return true;
    }

    @Override protected BaseBlock getBufferedFullBlock(BlockVector3 p) {
        return enabled ? blocks.get(p) : null;
    }

    private void place(BlockVector3 point, BaseBlock value) {
        try {
            getExtent().setBlock(point, value);
        } catch (WorldEditException failure) {
            throw new RuntimeException(failure);
        }
    }

    @Override protected Operation commitBefore() {
        if (!commitRequired()) return null;
        return new Operation() {
            @Override public Operation resume(RunContext run) throws WorldEditException {
                try {
                    blocks.forEach(BatchingExtent.this::place);
                } catch (RuntimeException failure) {
                    if (failure.getCause() instanceof WorldEditException cause) throw cause;
                    throw failure;
                }
                blocks.clear();
                return null;
            }

            @Override public void cancel() {}
        };
    }
}
