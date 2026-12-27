// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BlockCategory;
import java.util.Objects;

public class BlockCategoryMask extends AbstractExtentMask {
    private final BlockCategory category;

    public BlockCategoryMask(Extent extent, BlockCategory value) {
        super(extent);
        category = Objects.requireNonNull(value);
    }

    @Override public boolean test(BlockVector3 position) {
        return category.contains(getExtent().getBlock(position));
    }
}
