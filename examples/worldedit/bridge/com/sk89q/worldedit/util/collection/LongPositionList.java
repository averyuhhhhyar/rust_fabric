// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.collection;

import com.google.common.collect.AbstractIterator;
import com.sk89q.worldedit.math.BlockVector3;
import it.unimi.dsi.fastutil.longs.LongArrayList;
import java.util.Iterator;

class LongPositionList implements PositionList {
    private final LongArrayList words = new LongArrayList();

    @Override public BlockVector3 get(int index) { return BlockVector3.fromLongPackedForm(words.getLong(index)); }
    @Override public void add(BlockVector3 vector) { words.add(vector.toLongPackedForm()); }
    @Override public int size() { return words.size(); }
    @Override public void clear() { words.clear(); }
    @Override public Iterator<BlockVector3> iterator() { return ordered(false); }
    @Override public Iterator<BlockVector3> reverseIterator() { return ordered(true); }

    private Iterator<BlockVector3> ordered(boolean reverse) {
        var cursor = words.listIterator(reverse ? size() : 0);
        return new AbstractIterator<>() {
            @Override protected BlockVector3 computeNext() {
                if (reverse ? !cursor.hasPrevious() : !cursor.hasNext()) return endOfData();
                return BlockVector3.fromLongPackedForm(reverse ? cursor.previousLong() : cursor.nextLong());
            }
        };
    }
}
