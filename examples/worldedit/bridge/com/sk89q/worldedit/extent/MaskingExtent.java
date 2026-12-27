// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import java.util.Objects;

public class MaskingExtent extends AbstractDelegateExtent {
    private Mask mask;

    public MaskingExtent(Extent extent, Mask mask) {
        super(extent);
        this.mask = Objects.requireNonNull(mask);
    }

    public Mask getMask() { return mask; }
    public void setMask(Mask mask) { this.mask = Objects.requireNonNull(mask); }

    @Override public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 p, B block)
            throws WorldEditException {
        return mask.test(p) && super.setBlock(p, block);
    }

    @Override public boolean setBiome(BlockVector3 p, BiomeType biome) {
        return mask.test(p) && super.setBiome(p, biome);
    }
}
