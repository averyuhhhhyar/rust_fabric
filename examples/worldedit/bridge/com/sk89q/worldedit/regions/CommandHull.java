// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.polyhedron.Triangle;
import com.sk89q.worldedit.regions.selector.ConvexPolyhedralRegionSelector;
import com.sk89q.worldedit.world.World;

/** Internal transfer between command sessions and convex regions. Active
 * and deferred vertices precede ordered faces and an optional cached face.
 * Restore the final topology directly, without replaying the click history. */
public final class CommandHull {
    private CommandHull() {}

    public static int length(int[] data) {
        if (data.length < 9 || (data[1] != 28 && data[1] != 29)) {
            throw new IllegalStateException("Invalid convex selector header");
        }
        int active = data[5], deferred = data[6], faces = data[7], cached = data[8];
        long words = 9 + 3L * active + 3L * deferred + 9L * faces + 9L * cached;
        if (active < 0 || deferred < 0 || faces < 0 || cached < 0 || cached > 1 || words > data.length
                || (active == 0 && data[1] == 29) || (active < 2 && deferred != 0)
                || (active < 3 && faces != 0) || (active < 4 && cached != 0)) {
            throw new IllegalStateException("Invalid convex selector lengths");
        }
        return (int) words;
    }

    public static RegionSelector restore(World world, RegionSelector previous, int[] data) {
        length(data);
        boolean primary = data[1] == 29;
        // clear() deliberately preserves the last primary on the public API.
        // A command selection without a primary must start from a fresh owner.
        var selector = primary && previous.getClass() == ConvexPolyhedralRegionSelector.class
            ? (ConvexPolyhedralRegionSelector) previous : new ConvexPolyhedralRegionSelector(world);
        if (primary) selector.selectPrimary(point(data, 2), null);
        ((ConvexPolyhedralRegion) selector.getIncompleteRegion()).restore(data);
        return selector;
    }

    static BlockVector3 point(int[] data, int start) {
        return BlockVector3.at(data[start], data[start + 1], data[start + 2]);
    }

    static Triangle face(int[] data, int start) {
        return new Triangle(point(data, start).toVector3(), point(data, start + 3).toVector3(),
            point(data, start + 6).toVector3());
    }
}
