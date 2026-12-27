// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.biome;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.function.FlatRegionFunction;
import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.transform.Transform;
import java.util.Objects;

public class ExtentBiomeCopy implements RegionFunction, FlatRegionFunction {
    private final Extent source;
    private final BlockVector3 from;
    private final Extent destination;
    private final BlockVector3 to;
    private final Transform transform;

    public ExtentBiomeCopy(Extent source, BlockVector3 from, Extent destination, BlockVector3 to, Transform transform) {
        this.source = Objects.requireNonNull(source);
        this.from = Objects.requireNonNull(from);
        this.destination = Objects.requireNonNull(destination);
        this.to = Objects.requireNonNull(to);
        this.transform = Objects.requireNonNull(transform);
    }

    @Deprecated
    public ExtentBiomeCopy(Extent source, BlockVector2 from, Extent destination, BlockVector2 to, Transform transform) {
        this(source, from.toBlockVector3(), destination, to.toBlockVector3(), transform);
    }

    @Override public boolean apply(BlockVector3 point) throws WorldEditException {
        var biome = source.getBiome(point);
        var target = transform.apply(point.subtract(from).toVector3()).toBlockPoint();
        return destination.setBiome(target.add(to), biome);
    }

    @Deprecated
    @Override public boolean apply(BlockVector2 point) throws WorldEditException {
        boolean changed = false;
        for (long y = destination.getMinimumPoint().y(); y <= destination.getMaximumPoint().y(); y++) {
            changed |= apply(point.toBlockVector3((int) y));
        }
        return changed;
    }
}
