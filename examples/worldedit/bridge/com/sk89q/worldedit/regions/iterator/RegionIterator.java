// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions.iterator;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.CuboidRegion;
import com.sk89q.worldedit.regions.Region;
import java.util.Iterator;
import java.util.NoSuchElementException;
import java.util.Objects;

/** Keep callbacks lazy and in X, Y, Z order, unlike cuboid iteration's X, Z, Y. */
public class RegionIterator implements Iterator<BlockVector3> {
    private final Region region;
    private final Iterator<BlockVector3> bounds;
    private BlockVector3 pending;

    public RegionIterator(Region region) {
        this.region = Objects.requireNonNull(region);
        var max = region.getMaximumPoint();
        var min = region.getMinimumPoint();
        bounds = new CuboidRegion(BlockVector3.at(min.x(), min.z(), min.y()),
            BlockVector3.at(max.x(), max.z(), max.y())).iterator();
        advance();
    }

    private void advance() {
        pending = null;
        while (bounds.hasNext()) {
            var cell = bounds.next();
            var point = BlockVector3.at(cell.x(), cell.z(), cell.y());
            if (region.contains(point)) {
                pending = point;
                break;
            }
        }
    }

    @Override public boolean hasNext() { return pending != null; }

    @Override public BlockVector3 next() {
        if (pending == null) throw new NoSuchElementException();
        var result = BlockVector3.at(pending.x(), pending.y(), pending.z());
        advance();
        return result;
    }

    @Override public void remove() { throw new UnsupportedOperationException(); }
}
