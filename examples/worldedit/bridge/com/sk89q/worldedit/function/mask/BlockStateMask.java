// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.blocks.Blocks;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.world.block.BlockType;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;

public class BlockStateMask extends AbstractExtentMask {
    private final Map<String, String> requested;
    private final boolean strict;
    private final Map<BlockType, Map<Property<Object>, Object>> resolved = new HashMap<>();

    public BlockStateMask(Extent extent, Map<String, String> states, boolean strict) {
        super(extent);
        requested = states;
        this.strict = strict;
    }

    @Override
    public boolean test(BlockVector3 vector) {
        var state = getExtent().getBlock(vector);
        var filters = resolved.computeIfAbsent(state.getBlockType(), type -> Blocks.resolveProperties(requested, type));
        if (strict && filters.isEmpty()) return false;
        for (var filter : filters.entrySet()) {
            if (!Objects.equals(state.getState(filter.getKey()), filter.getValue())) return false;
        }
        return true;
    }

    @Override public Mask2D toMask2D() { return null; }
}
