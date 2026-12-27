// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.validation;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.AbstractDelegateExtent;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BlockStateHolder;

public class DataValidatorExtent extends AbstractDelegateExtent {
    private final int minY;
    private final int maxY;

    public DataValidatorExtent(Extent extent, World world) {
        this(extent, world.getMinY(), world.getMaxY());
    }

    public DataValidatorExtent(Extent extent, int minY, int maxY) {
        super(extent);
        this.minY = minY;
        this.maxY = maxY;
    }

    @Override public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 p, B block)
            throws WorldEditException {
        int y = p.y();
        var type = block.getBlockType();
        return y >= minY && y <= maxY && type != null && super.setBlock(p, block);
    }

    @Override public boolean setBiome(BlockVector3 p, BiomeType biome) {
        return p.y() >= minY && p.y() <= maxY && super.setBiome(p, biome);
    }
}
