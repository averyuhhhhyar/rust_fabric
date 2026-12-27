// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions.iterator;

import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.CuboidRegion;
import com.sk89q.worldedit.regions.Region;
import java.util.Iterator;
import java.util.NoSuchElementException;

/** Page the candidate rectangle in Rust. Retain one accepted column so a
 * custom region still observes each contains() callback in the same order. */
public class FlatRegionIterator implements Iterator<BlockVector2> {
    private final Region region;
    private final Iterator<BlockVector3> cells;
    private BlockVector2 current;

    public FlatRegionIterator(Region region) {
        this.region = region;
        var min = region.getMinimumPoint();
        var max = region.getMaximumPoint();
        cells = new CuboidRegion(min, max.withY(min.y())).iterator();
        advance();
    }

    private void advance() {
        current = null;
        while (cells.hasNext()) {
            var point = cells.next();
            if (region.contains(point)) {
                current = point.toBlockVector2();
                break;
            }
        }
    }

    @Override public boolean hasNext() { return current != null; }

    @Override public BlockVector2 next() {
        if (current == null) throw new NoSuchElementException();
        var result = current;
        advance();
        return result;
    }
}
