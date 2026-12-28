// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions.factory;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.CuboidRegion;
import com.sk89q.worldedit.regions.Region;

public class FixedHeightCuboidRegionFactory implements RegionFactory {
    private final int minY;
    private final int maxY;

    public FixedHeightCuboidRegionFactory(int minY, int maxY) {
        this.minY = minY;
        this.maxY = maxY;
    }

    @Override public Region createCenteredAt(BlockVector3 position, double size) {
        var box = CuboidRegion.fromCenter(position, (int) size);
        box.setPos1(box.getPos1().withY(minY));
        box.setPos2(box.getPos2().withY(maxY));
        return box;
    }
}
