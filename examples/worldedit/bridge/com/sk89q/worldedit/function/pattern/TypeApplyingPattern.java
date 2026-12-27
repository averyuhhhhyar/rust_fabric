// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.pattern;

import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;

public class TypeApplyingPattern extends AbstractExtentPattern {
    private final Pattern source;

    public TypeApplyingPattern(Extent extent, BlockState state) {
        this(extent, (Pattern) state);
    }

    public TypeApplyingPattern(Extent extent, Pattern source) {
        super(extent);
        this.source = source;
    }

    @SuppressWarnings("unchecked")
    @Override public BaseBlock applyBlock(BlockVector3 position) {
        var original = getExtent().getBlock(position);
        var block = source.applyBlock(position).toImmutableState();
        for (var entry : original.getStates().entrySet()) {
            block = block.with((Property<Object>) entry.getKey(), entry.getValue());
        }
        return block.toBaseBlock();
    }
}
