// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.pattern;

import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockTypes;

public class WaterloggedRemover extends AbstractExtentPattern {
    public WaterloggedRemover(Extent extent) { super(extent); }

    @Override public BaseBlock applyBlock(BlockVector3 position) {
        var block = getExtent().getFullBlock(position);
        @SuppressWarnings("unchecked")
        var property = (Property<Object>) block.getBlockType().getPropertyMap().get("waterlogged");
        return property == null ? BlockTypes.AIR.getDefaultState().toBaseBlock() : block.with(property, false);
    }
}
