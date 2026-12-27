// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.pattern;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BaseBlock;

/** Forward each intermediate block so later stages can observe it. */
public class ExtentBufferedCompositePattern extends AbstractExtentPattern {
    private final Pattern[] stages;

    public ExtentBufferedCompositePattern(Extent extent, Pattern... stages) {
        super(extent);
        if (stages.length == 0) throw new IllegalArgumentException("patterns cannot be empty");
        this.stages = stages;
    }

    @Override public BaseBlock applyBlock(BlockVector3 position) {
        BaseBlock result = null;
        for (var stage : stages) {
            result = stage.applyBlock(position);
            try {
                getExtent().setBlock(position, result);
            } catch (WorldEditException ignored) {
                // The stock composite continues when a custom extent rejects a stage.
            }
        }
        return result;
    }
}
