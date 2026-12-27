// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import com.sk89q.worldedit.math.BlockVector3;
import java.util.HashSet;

/** Use the running JDK's tree-bin traversal for unusually clustered path coordinates. */
public final class PathOrder {
    private PathOrder() {}

    public static void sort(int[] xyz) {
        if (xyz.length % 3 != 0) {
            throw new IllegalArgumentException("Incomplete path coordinates");
        }
        var points = new HashSet<BlockVector3>();
        for (int i = 0; i < xyz.length; i += 3) {
            if (!points.add(BlockVector3.at(xyz[i], xyz[i + 1], xyz[i + 2]))) {
                throw new IllegalArgumentException("Duplicate path point");
            }
        }
        int i = 0;
        for (var point : points) {
            xyz[i++] = point.x();
            xyz[i++] = point.y();
            xyz[i++] = point.z();
        }
    }
}
