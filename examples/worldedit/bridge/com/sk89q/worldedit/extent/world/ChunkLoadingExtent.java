// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.world;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.AbstractDelegateExtent;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import java.util.Objects;

public class ChunkLoadingExtent extends AbstractDelegateExtent {
    private final World world;
    private final boolean enabled;

    public ChunkLoadingExtent(Extent extent, World world) { this(extent, world, true); }

    public ChunkLoadingExtent(Extent extent, World world, boolean enabled) {
        super(extent);
        this.world = Objects.requireNonNull(world);
        this.enabled = enabled;
    }

    @Override public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 p, B block)
            throws WorldEditException {
        if (enabled) world.checkLoadedChunk(p);
        return super.setBlock(p, block);
    }

    @Override public boolean setBiome(BlockVector3 p, BiomeType biome) {
        if (enabled) world.checkLoadedChunk(p);
        return super.setBiome(p, biome);
    }
}
