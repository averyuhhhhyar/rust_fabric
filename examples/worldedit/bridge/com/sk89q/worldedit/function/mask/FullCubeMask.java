// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;

public final class FullCubeMask extends AbstractExtentMask {
    public FullCubeMask(Extent extent) { super(extent); }

    @Override
    public boolean test(BlockVector3 vector) {
        return getExtent().getBlock(vector).getBlockType().getMaterial().isFullCube();
    }
}
