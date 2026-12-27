// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions.shape;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.world.biome.BiomeType;

public abstract class ArbitraryBiomeShape {
    private final Region extent;
    private final ShapeCache<BiomeType> cache;

    public ArbitraryBiomeShape(Region extent) {
        this.extent = extent;
        cache = new ShapeCache<>(extent);
    }

    protected Iterable<BlockVector3> getExtent() { return extent; }

    protected abstract BiomeType getBiome(int x, int y, int z, BiomeType defaultBaseBiome);

    public int generate(EditSession editSession, BiomeType baseBiome, boolean hollow) {
        try {
            return cache.generate(this::getExtent, hollow, baseBiome,
                    (point, biome) -> getBiome(point.x(), point.y(), point.z(), biome),
                    (point, biome) -> {
                        editSession.setBiome(point, biome);
                        // WorldEdit counts attempted biome writes, even if refused.
                        return true;
                    });
        } catch (MaxChangedBlocksException impossible) {
            throw new AssertionError(impossible);
        }
    }
}
