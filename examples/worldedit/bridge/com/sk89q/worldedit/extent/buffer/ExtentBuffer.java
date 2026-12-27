// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.buffer;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.AbstractBufferingExtent;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.function.mask.Masks;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.collection.BlockMap;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import java.util.Map;
import java.util.Objects;

/** Buffer the first full-block read as well as later writes at masked positions. */
public class ExtentBuffer extends AbstractBufferingExtent {
    private final Map<BlockVector3, BaseBlock> blocks = BlockMap.create();
    private final Mask mask;

    public ExtentBuffer(Extent extent) { this(extent, Masks.alwaysTrue()); }

    public ExtentBuffer(Extent extent, Mask mask) {
        super(Objects.requireNonNull(extent));
        this.mask = Objects.requireNonNull(mask);
    }

    @Override protected BaseBlock getBufferedFullBlock(BlockVector3 point) {
        return mask.test(point) ? blocks.computeIfAbsent(point, p -> getExtent().getFullBlock(p)) : null;
    }

    @Override public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 point, B value)
            throws WorldEditException {
        if (!mask.test(point)) return false;
        blocks.put(point, value.toBaseBlock());
        return true;
    }
}
