// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.math;

import java.util.Comparator;

/** Compare the region file and then the chunk, allowing ties within a chunk. */
public class RegionOptimizedChunkComparator {
    public static final Comparator<BlockVector3> INSTANCE = Comparator
        .comparing((BlockVector3 v) -> v.toBlockVector2().shr(9), BlockVector2.COMPARING_GRID_ARRANGEMENT)
        .thenComparing(v -> v.toBlockVector2().shr(4), BlockVector2.COMPARING_GRID_ARRANGEMENT);

    private RegionOptimizedChunkComparator() {}
}
