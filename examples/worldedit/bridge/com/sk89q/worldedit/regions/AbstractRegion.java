// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions;

import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.world.World;
import java.util.ArrayList;
import java.util.List;

public abstract class AbstractRegion implements Region {
    protected World world;

    public AbstractRegion(World world) { this.world = world; }
    public World getWorld() { return world; }
    public void setWorld(World world) { this.world = world; }

    protected final int getWorldMinY() {
        return world == null ? Integer.MIN_VALUE : world.getMinY();
    }

    protected final int getWorldMaxY() {
        return world == null ? Integer.MAX_VALUE : world.getMaxY();
    }

    public Vector3 getCenter() {
        return getMinimumPoint().add(getMaximumPoint()).toVector3().divide(2);
    }

    public int getWidth() { return getMaximumPoint().x() - getMinimumPoint().x() + 1; }
    public int getHeight() { return getMaximumPoint().y() - getMinimumPoint().y() + 1; }
    public int getLength() { return getMaximumPoint().z() - getMinimumPoint().z() + 1; }

    public long getVolume() {
        var min = getMinimumPoint();
        var max = getMaximumPoint();
        return (max.x() - min.x() + 1L) * (max.y() - min.y() + 1L) * (max.z() - min.z() + 1L);
    }

    public List<BlockVector2> polygonize(int maxPoints) {
        if (maxPoints >= 0 && maxPoints < 4) {
            throw new IllegalArgumentException("Cannot polygonize an AbstractRegion with no overridden polygonize method into less than 4 points.");
        }
        var min = getMinimumPoint();
        var max = getMaximumPoint();
        return new ArrayList<>(List.of(min.toBlockVector2(), BlockVector2.at(min.x(), max.z()),
            max.toBlockVector2(), BlockVector2.at(max.x(), min.z())));
    }

    @Override
    public AbstractRegion clone() {
        try {
            return (AbstractRegion) super.clone();
        } catch (CloneNotSupportedException impossible) {
            throw new AssertionError(impossible);
        }
    }
}
