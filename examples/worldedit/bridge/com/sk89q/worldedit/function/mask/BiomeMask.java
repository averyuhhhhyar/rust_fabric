// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.biome.BiomeType;
import java.util.Arrays;
import java.util.Collection;
import java.util.HashSet;
import java.util.Objects;
import java.util.Set;

public class BiomeMask extends AbstractMask {
    private final Extent extent;
    private final Set<BiomeType> types = new HashSet<>();

    public BiomeMask(Extent extent, Collection<BiomeType> biomes) {
        this.extent = Objects.requireNonNull(extent);
        types.addAll(biomes);
    }

    public BiomeMask(Extent extent, BiomeType... biomes) { this(extent, Arrays.asList(biomes)); }
    public void add(Collection<BiomeType> biomes) { types.addAll(biomes); }
    public void add(BiomeType... biomes) { add(Arrays.asList(biomes)); }
    public Collection<BiomeType> getBiomes() { return types; }

    @Override public boolean test(BlockVector3 position) {
        return types.contains(extent.getBiome(position));
    }
}
