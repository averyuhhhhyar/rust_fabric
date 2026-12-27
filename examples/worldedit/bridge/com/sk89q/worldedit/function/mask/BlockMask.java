// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BaseBlock;
import java.util.Arrays;
import java.util.Collection;
import java.util.HashSet;
import java.util.Set;

public class BlockMask extends AbstractExtentMask {
    private final Set<BaseBlock> blocks;

    public BlockMask(Extent extent, Collection<BaseBlock> values) {
        super(extent);
        blocks = new HashSet<>();
        blocks.addAll(values);
    }

    public BlockMask(Extent extent, BaseBlock... values) { this(extent, Arrays.asList(values)); }
    public void add(Collection<BaseBlock> values) { blocks.addAll(values); }
    public void add(BaseBlock... values) { add(Arrays.asList(values)); }
    public Collection<BaseBlock> getBlocks() { return blocks; }

    @Override
    public boolean test(BlockVector3 vector) {
        var state = getExtent().getBlock(vector);
        for (var candidate : blocks) {
            if (candidate.equalsFuzzy(state)) return true;
        }
        return false;
    }
}
