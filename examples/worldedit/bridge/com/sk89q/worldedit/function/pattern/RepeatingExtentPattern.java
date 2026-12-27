// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.pattern;

import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BaseBlock;
import dev.rustfabric.worldedit.PatternSampling;
import java.util.Objects;

/** Tile the extent over the world coordinate grid, preserving full block data. */
public class RepeatingExtentPattern extends AbstractExtentPattern {
    private final int[] size;
    private BlockVector3 origin;
    private BlockVector3 offset;

    public RepeatingExtentPattern(Extent extent, BlockVector3 origin, BlockVector3 offset) {
        super(extent);
        this.origin = origin;
        this.offset = offset;
        this.size = coordinates(extent.getMaximumPoint().subtract(extent.getMinimumPoint()).add(1, 1, 1));
    }

    public BlockVector3 getOffset() { return offset; }
    public void setOffset(BlockVector3 value) { offset = Objects.requireNonNull(value); }
    public BlockVector3 getOrigin() { return origin; }
    public void setOrigin(BlockVector3 value) { origin = Objects.requireNonNull(value); }

    private static int[] coordinates(BlockVector3 value) {
        return new int[]{value.x(), value.y(), value.z()};
    }

    @Override public BaseBlock applyBlock(BlockVector3 position) {
        var xyz = coordinates(position);
        if (!PatternSampling.wrap(xyz, size, coordinates(origin), coordinates(offset))) {
            throw new ArithmeticException("/ by zero");
        }
        return getExtent().getFullBlock(BlockVector3.at(xyz[0], xyz[1], xyz[2]));
    }
}
