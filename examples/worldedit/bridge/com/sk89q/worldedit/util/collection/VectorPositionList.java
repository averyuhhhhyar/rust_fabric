// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.collection;

import com.google.common.collect.AbstractIterator;
import com.sk89q.worldedit.math.BlockVector3;
import it.unimi.dsi.fastutil.ints.IntArrayList;
import java.util.Iterator;

class VectorPositionList implements PositionList {
    private final IntArrayList xs = new IntArrayList();
    private final IntArrayList ys = new IntArrayList();
    private final IntArrayList zs = new IntArrayList();

    @Override public BlockVector3 get(int index) {
        return BlockVector3.at(xs.getInt(index), ys.getInt(index), zs.getInt(index));
    }

    @Override public void add(BlockVector3 vector) {
        xs.add(vector.x());
        ys.add(vector.y());
        zs.add(vector.z());
    }

    @Override public void clear() {
        xs.clear();
        ys.clear();
        zs.clear();
    }

    @Override public int size() { return xs.size(); }
    @Override public Iterator<BlockVector3> iterator() { return ordered(false); }
    @Override public Iterator<BlockVector3> reverseIterator() { return ordered(true); }

    private Iterator<BlockVector3> ordered(boolean reverse) {
        int start = reverse ? size() : 0;
        var x = xs.listIterator(start);
        var y = ys.listIterator(start);
        var z = zs.listIterator(start);
        return new AbstractIterator<>() {
            @Override protected BlockVector3 computeNext() {
                if (reverse ? !x.hasPrevious() : !x.hasNext()) return endOfData();
                return reverse
                    ? BlockVector3.at(x.previousInt(), y.previousInt(), z.previousInt())
                    : BlockVector3.at(x.nextInt(), y.nextInt(), z.nextInt());
            }
        };
    }
}
