// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.world.biome.BiomeType;
import java.util.Arrays;
import java.util.Collection;
import java.util.HashSet;
import java.util.Objects;
import java.util.Set;

/** @deprecated Use {@link BiomeMask} for three-dimensional biome lookups. */
@Deprecated
public class BiomeMask2D extends AbstractMask2D {
    private final Extent extent;
    private final Set<BiomeType> biomes;

    public BiomeMask2D(Extent extent, Collection<BiomeType> biomes) {
        this.extent = Objects.requireNonNull(extent);
        this.biomes = new HashSet<>(biomes);
    }

    public BiomeMask2D(Extent extent, BiomeType... biomes) { this(extent, Arrays.asList(biomes)); }
    public void add(Collection<BiomeType> values) { biomes.addAll(values); }
    public void add(BiomeType... values) { add(Arrays.asList(values)); }
    public Collection<BiomeType> getBiomes() { return biomes; }

    @Override public boolean test(BlockVector2 point) {
        return biomes.contains(extent.getBiome(point));
    }
}
