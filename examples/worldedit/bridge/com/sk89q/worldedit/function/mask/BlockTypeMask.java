// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BlockType;
import java.util.Arrays;
import java.util.Collection;
import java.util.HashSet;
import java.util.Set;

public class BlockTypeMask extends AbstractExtentMask {
    private final Set<BlockType> blocks;

    public BlockTypeMask(Extent extent, Collection<BlockType> values) {
        super(extent);
        blocks = new HashSet<>();
        blocks.addAll(values);
    }

    public BlockTypeMask(Extent extent, BlockType... values) { this(extent, Arrays.asList(values)); }
    public void add(Collection<BlockType> values) { blocks.addAll(values); }
    public void add(BlockType... values) { add(Arrays.asList(values)); }
    public Collection<BlockType> getBlocks() { return blocks; }

    @Override
    public boolean test(BlockVector3 vector) {
        return blocks.contains(getExtent().getBlock(vector).getBlockType());
    }
}
