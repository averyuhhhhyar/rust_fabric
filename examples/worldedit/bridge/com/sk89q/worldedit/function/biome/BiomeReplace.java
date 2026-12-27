// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.biome;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.function.FlatRegionFunction;
import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.function.pattern.BiomePattern;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.biome.BiomeType;
import java.util.Objects;

public class BiomeReplace implements FlatRegionFunction, RegionFunction {
    private final Extent extent;
    private final BiomePattern pattern;

    public BiomeReplace(Extent extent, BiomeType biome) { this(extent, (BiomePattern) biome); }

    public BiomeReplace(Extent extent, BiomePattern pattern) {
        this.extent = Objects.requireNonNull(extent);
        this.pattern = Objects.requireNonNull(pattern);
    }

    @Override public boolean apply(BlockVector3 point) throws WorldEditException {
        return extent.setBiome(point, pattern.applyBiome(point));
    }

    @Deprecated
    @Override public boolean apply(BlockVector2 column) throws WorldEditException {
        boolean changed = false;
        for (long y = extent.getMinimumPoint().y(); y <= extent.getMaximumPoint().y(); y++) {
            changed |= apply(column.toBlockVector3((int) y));
        }
        return changed;
    }
}
