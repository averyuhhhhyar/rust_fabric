// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.collection;

import com.sk89q.worldedit.math.BlockVector3;
import java.util.Iterator;

/** Primitive storage for JVM callers, keeping extended coordinates outside the packed format. */
interface PositionList {
    static PositionList create(boolean extendedYLimit) {
        return extendedYLimit ? new VectorPositionList() : new LongPositionList();
    }

    BlockVector3 get(int index);
    void add(BlockVector3 vector);
    int size();
    void clear();
    Iterator<BlockVector3> iterator();
    Iterator<BlockVector3> reverseIterator();
}
