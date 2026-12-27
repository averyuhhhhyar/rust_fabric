// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.math.geom;

import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.Vector2;
import dev.rustfabric.worldedit.RoundGeometry;
import java.util.ArrayList;
import java.util.List;

public final class Polygons {
    private Polygons() {}

    public static List<BlockVector2> polygonizeCylinder(BlockVector2 center, Vector2 radius, int maxPoints) {
        int count = RoundGeometry.vertices(radius.x(), radius.z());
        // The selector's point limit is exclusive, even when exactly met.
        if (maxPoints >= 0 && count >= maxPoints) count = maxPoints - 1;
        var result = new ArrayList<BlockVector2>(count);
        int[] page = new int[2 * Math.min(1024, count)];
        while (result.size() < count) {
            int size = RoundGeometry.outline(radius.x(), radius.z(), result.size(), count, page);
            if (size <= 0 || size > page.length / 2 || size > count - result.size()) {
                throw new IllegalStateException("Invalid cylinder outline page");
            }
            for (int i = 0; i < 2 * size; i += 2) result.add(center.add(page[i], page[i + 1]));
        }
        return result;
    }
}
