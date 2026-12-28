// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions.factory;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector2;
import com.sk89q.worldedit.regions.CylinderRegion;
import com.sk89q.worldedit.regions.Region;

public class CylinderRegionFactory implements RegionFactory {
    private final double height;

    public CylinderRegionFactory(double height) { this.height = height; }

    @Override public Region createCenteredAt(BlockVector3 position, double size) {
        int half = (int) (height / 2.0);
        return new CylinderRegion(position, Vector2.at(size, size), position.y() - half, position.y() + half);
    }
}
