// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions;

import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import dev.rustfabric.worldedit.RegionGeometry;
import java.util.Iterator;
import java.util.NoSuchElementException;

/** Bounded traversal through the shared Rust region iterator. */
final class RegionPages implements Iterator<BlockVector3> {
    private static final int HEADER = 10;
    private static final int[] EMPTY = new int[0];
    private final int[] frame;
    private final int[] vertices;
    private int index;
    private int limit;

    RegionPages(Region region, boolean flat, int[] vertices) {
        this(region.getMinimumPoint(), region.getMaximumPoint(), flat, vertices, true);
    }

    RegionPages(BlockVector3 min, BlockVector3 max) {
        this(min, max, false, null, false);
    }

    private RegionPages(BlockVector3 min, BlockVector3 max, boolean flat, int[] vertices, boolean useSentinel) {
        this.vertices = vertices;
        if (min.x() > max.x() || min.y() > max.y() || min.z() > max.z()) {
            frame = new int[HEADER];
            return;
        }
        int top = flat ? min.y() : max.y();
        // Only size the next page. The entire volume may not fit in a long.
        long cells = Math.min(1024, max.x() - (long) min.x() + 1);
        cells = Math.min(1024, cells * (max.z() - (long) min.z() + 1));
        cells = Math.min(1024, cells * (top - (long) min.y() + 1));
        frame = new int[HEADER + 3 * (int) cells];
        frame[0] = frame[6] = min.x();
        frame[1] = frame[7] = min.y();
        frame[2] = frame[8] = min.z();
        frame[3] = max.x();
        frame[4] = top;
        frame[5] = max.z();
        frame[9] = useSentinel && min.x() == Integer.MIN_VALUE ? 0 : 1;
    }

    static Iterator<BlockVector2> columns(Region region, int[] vertices) {
        var pages = new RegionPages(region, true, vertices);
        return new Iterator<>() {
            public boolean hasNext() { return pages.hasNext(); }
            public BlockVector2 next() { return pages.next().toBlockVector2(); }
        };
    }

    public boolean hasNext() {
        while (index == limit && frame[9] != 0) {
            int count = RegionGeometry.page(vertices == null ? EMPTY : vertices, vertices != null, frame);
            if (count < 0 || count > (frame.length - HEADER) / 3) {
                throw new IllegalStateException("Invalid region iterator page");
            }
            index = HEADER;
            limit = HEADER + 3 * count;
        }
        return index < limit;
    }

    public BlockVector3 next() {
        if (!hasNext()) throw new NoSuchElementException();
        int at = index;
        index += 3;
        return BlockVector3.at(frame[at], frame[at + 1], frame[at + 2]);
    }
}
