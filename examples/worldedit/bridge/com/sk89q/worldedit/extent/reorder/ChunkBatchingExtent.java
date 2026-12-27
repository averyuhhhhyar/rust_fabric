// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.reorder;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.AbstractBufferingExtent;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.function.operation.RunContext;
import com.sk89q.worldedit.internal.util.RegionOptimizedVectorSorter;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.collection.BlockMap;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import java.util.ArrayList;

/** Sort buffered positions together in Rust. Look up their live values during
 * the commit because a delegate can replace a later entry, or fail mid-batch. */
public class ChunkBatchingExtent extends AbstractBufferingExtent {
    private final BlockMap<BaseBlock> pending = BlockMap.createForBaseBlock();
    private boolean enabled;

    public ChunkBatchingExtent(Extent extent) { this(extent, true); }

    public ChunkBatchingExtent(Extent extent, boolean enabled) {
        super(extent);
        this.enabled = enabled;
    }

    public void setEnabled(boolean enabled) { this.enabled = enabled; }
    public boolean isEnabled() { return enabled; }
    public boolean commitRequired() { return enabled; }

    @Override public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 point, B state)
            throws WorldEditException {
        if (!enabled) return setDelegateBlock(point, state);
        pending.put(point, state.toBaseBlock());
        return true;
    }

    @Override protected BaseBlock getBufferedFullBlock(BlockVector3 point) {
        return enabled ? pending.get(point) : null;
    }

    @Override protected Operation commitBefore() {
        if (!commitRequired()) return null;
        return new Operation() {
            @Override public Operation resume(RunContext run) throws WorldEditException {
                var positions = new ArrayList<>(pending.keySet());
                RegionOptimizedVectorSorter.sort(positions);
                for (var point : positions) getExtent().setBlock(point, pending.get(point));
                pending.clear();
                return null;
            }

            @Override public void cancel() {}
        };
    }
}
