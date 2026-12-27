// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions;

import com.google.common.collect.Iterators;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.World;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Iterator;
import java.util.List;
import java.util.Objects;

/** WorldEdit concatenates the child regions, preserving repeated edges and corners. */
public class RegionIntersection extends AbstractRegion {
    private final List<Region> children;

    public RegionIntersection(List<Region> regions) { this(null, regions); }
    public RegionIntersection(Region... regions) { this(null, regions); }
    public RegionIntersection(World world, Region... regions) { this(world, Arrays.asList(regions)); }

    public RegionIntersection(World world, List<Region> regions) {
        super(world);
        if (regions.isEmpty()) throw new IllegalArgumentException("empty region list is not supported");
        children = new ArrayList<>(regions);
    }

    @Override public BlockVector3 getMinimumPoint() {
        var min = children.getFirst().getMinimumPoint();
        for (int i = 1; i < children.size(); i++) min = children.get(i).getMinimumPoint().getMinimum(min);
        return min;
    }

    @Override public BlockVector3 getMaximumPoint() {
        var max = children.getFirst().getMaximumPoint();
        for (int i = 1; i < children.size(); i++) max = children.get(i).getMaximumPoint().getMaximum(max);
        return max;
    }

    @Override public void expand(BlockVector3... changes) throws RegionOperationException {
        Objects.requireNonNull(changes);
        throw new RegionOperationException(TranslatableComponent.of("worldedit.selection.intersection.error.cannot-expand"));
    }

    @Override public void contract(BlockVector3... changes) throws RegionOperationException {
        Objects.requireNonNull(changes);
        throw new RegionOperationException(TranslatableComponent.of("worldedit.selection.intersection.error.cannot-contract"));
    }

    @Override public boolean contains(BlockVector3 point) {
        Objects.requireNonNull(point);
        for (Region child : children) if (child.contains(point)) return true;
        return false;
    }

    @Override public Iterator<BlockVector3> iterator() {
        return Iterators.concat(Iterators.transform(children.iterator(), Region::iterator));
    }
}
