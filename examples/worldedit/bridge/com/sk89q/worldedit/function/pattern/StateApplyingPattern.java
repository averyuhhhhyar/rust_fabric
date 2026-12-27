// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.pattern;

import com.sk89q.worldedit.blocks.Blocks;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockType;
import java.util.HashMap;
import java.util.Map;

/** Resolve property values against the block type on first use. */
public class StateApplyingPattern extends AbstractExtentPattern {
    private final Map<String, String> requested;
    private final Map<BlockType, Map<Property<Object>, Object>> resolved = new HashMap<>();

    public StateApplyingPattern(Extent extent, Map<String, String> states) {
        super(extent);
        requested = states;
    }

    @Override public BaseBlock applyBlock(BlockVector3 position) {
        var block = getExtent().getBlock(position);
        var properties = resolved.computeIfAbsent(block.getBlockType(), type -> Blocks.resolveProperties(requested, type));
        for (var entry : properties.entrySet()) {
            block = block.with(entry.getKey(), entry.getValue());
        }
        return block.toBaseBlock();
    }
}
