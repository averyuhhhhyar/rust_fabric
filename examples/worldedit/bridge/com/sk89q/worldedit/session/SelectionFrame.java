// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.session;

import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.RegionSelector;
import com.sk89q.worldedit.regions.selector.CuboidRegionSelector;
import com.sk89q.worldedit.regions.selector.ExtendingCuboidRegionSelector;
import com.sk89q.worldedit.regions.selector.ExtendingPolygonal2DRegionSelector;
import com.sk89q.worldedit.regions.selector.Polygonal2DRegionSelector;
import com.sk89q.worldedit.world.World;

/** Owned snapshot of an assigned command selection. The first eight words
 * retain the legacy header, followed by a vertex count and ordered XZ pairs. */
final class SelectionFrame {
    static final int HEADER = 9;
    private static final int PRIMARY = 1;
    private static final int SECONDARY = 2;
    private static final int EXTEND = 4;
    private static final int POLYGON = 8;

    private SelectionFrame() {}

    static int length(int[] data) {
        int flags = data[1];
        boolean polygon = flags >= POLYGON;
        int count = data[8];
        if (flags < -1 || flags > (POLYGON | EXTEND | PRIMARY) || (polygon && (flags & SECONDARY) != 0)
                || count < 0 || count > (data.length - HEADER) / 2 || (!polygon && count != 0)
                || (polygon && (data[5] > data[6] || (count == 0 && (flags & PRIMARY) != 0)))) {
            throw new IllegalStateException("Invalid command selector frame");
        }
        return HEADER + count * 2;
    }

    static RegionSelector apply(World world, RegionSelector previous, int[] data) {
        // An unsupported region must not appear as its bounding cuboid.
        int flags = Math.max(0, data[1]);
        boolean extend = (flags & EXTEND) != 0;
        if ((flags & POLYGON) != 0) return polygon(world, previous, data, extend);
        int corners = flags & (PRIMARY | SECONDARY);
        // An extending selector can inherit one incomplete corner on a mode
        // switch. Its ordinary first click would set both corners instead.
        if (extend && (corners == PRIMARY || corners == SECONDARY)) {
            var source = new CuboidRegionSelector(world);
            fill(source, data, corners);
            return new ExtendingCuboidRegionSelector(source);
        }
        var type = extend ? ExtendingCuboidRegionSelector.class : CuboidRegionSelector.class;
        var result = previous.getClass() == type ? (CuboidRegionSelector) previous
            : extend ? new ExtendingCuboidRegionSelector(world) : new CuboidRegionSelector(world);
        result.clear();
        fill(result, data, corners);
        return result;
    }

    private static void fill(CuboidRegionSelector selector, int[] data, int corners) {
        if ((corners & PRIMARY) != 0) selector.selectPrimary(BlockVector3.at(data[2], data[3], data[4]), null);
        if ((corners & SECONDARY) != 0) selector.selectSecondary(BlockVector3.at(data[5], data[6], data[7]), null);
    }

    private static RegionSelector polygon(World world, RegionSelector previous, int[] data, boolean extend) {
        var type = extend ? ExtendingPolygonal2DRegionSelector.class : Polygonal2DRegionSelector.class;
        var result = previous.getClass() == type ? (Polygonal2DRegionSelector) previous
            : extend ? new ExtendingPolygonal2DRegionSelector(world) : new Polygonal2DRegionSelector(world);
        result.clear();
        if ((data[1] & PRIMARY) != 0) result.selectPrimary(BlockVector3.at(data[2], data[3], data[4]), null);
        if (data[8] == 0) return result;

        // polygonize exposes the mutable vertex list. Restore it in one pass
        // without replaying point limits, nearest-edge searches or deduplication.
        var shape = result.getIncompleteRegion();
        var points = shape.polygonize(Integer.MAX_VALUE);
        points.clear();
        for (int i = 0; i < data[8]; i++) {
            int word = HEADER + i * 2;
            points.add(BlockVector2.at(data[word], data[word + 1]));
        }
        // Keep the upper end above the new floor while the bounds recalculate.
        shape.expandY(data[6]);
        shape.setMinimumY(data[5]);
        shape.setMaximumY(data[6]);
        return result;
    }
}
