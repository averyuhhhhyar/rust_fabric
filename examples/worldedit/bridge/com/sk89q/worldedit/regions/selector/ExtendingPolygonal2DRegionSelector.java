// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions.selector;

import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.RegionSelector;
import com.sk89q.worldedit.regions.selector.limit.SelectorLimits;
import com.sk89q.worldedit.world.World;
import dev.rustfabric.worldedit.SelectionEdges;
import java.util.List;

public class ExtendingPolygonal2DRegionSelector extends Polygonal2DRegionSelector {
    public ExtendingPolygonal2DRegionSelector() {}
    public ExtendingPolygonal2DRegionSelector(World world) { super(world); }
    public ExtendingPolygonal2DRegionSelector(RegionSelector previous) { super(previous); }
    public ExtendingPolygonal2DRegionSelector(World world, List<BlockVector2> points, int minY, int maxY) {
        super(world, points, minY, maxY);
    }

    @Override public boolean selectSecondary(BlockVector3 point, SelectorLimits limits) {
        if (region.size() < 3) return super.selectSecondary(point, limits);
        int[] xz = new int[Math.multiplyExact(region.size(), 2)];
        int word = 0;
        for (var vertex : region.getPoints()) {
            xz[word++] = vertex.x();
            xz[word++] = vertex.z();
        }
        int index = SelectionEdges.insertion(xz, point.x(), point.z());
        if (index == -1) return false;
        assert index >= 0;
        region.addPoint(index, point.toBlockVector2());
        region.expandY(point.y());
        return true;
    }

    @Override public void explainSecondarySelection(Actor actor, LocalSession session, BlockVector3 point) {
        explainPoint(actor, point);
        explainRegionAdjust(actor, session);
    }
}
