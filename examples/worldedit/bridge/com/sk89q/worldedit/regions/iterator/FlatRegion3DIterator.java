// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions.iterator;

import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.FlatRegion;
import java.util.Iterator;
import java.util.NoSuchElementException;
import java.util.Objects;

/** Consume a caller-supplied column order from bottom to top. */
public class FlatRegion3DIterator implements Iterator<BlockVector3> {
    private final Iterator<BlockVector2> columns;
    private final int floor;
    private final int ceiling;
    private BlockVector2 column;
    private int y;

    public FlatRegion3DIterator(FlatRegion region) { this(region, region.asFlatRegion().iterator()); }

    public FlatRegion3DIterator(FlatRegion region, Iterator<BlockVector2> columns) {
        this.columns = Objects.requireNonNull(columns);
        floor = region.getMinimumY();
        ceiling = region.getMaximumY();
        advance();
    }

    private void advance() {
        column = columns.hasNext() ? columns.next() : null;
        y = floor;
    }

    @Override public boolean hasNext() { return column != null; }

    @Override public BlockVector3 next() {
        if (column == null) throw new NoSuchElementException();
        var point = column.toBlockVector3(y);
        if (y < ceiling) y++;
        else advance();
        return point;
    }

    @Override public void remove() { throw new UnsupportedOperationException(); }
}
