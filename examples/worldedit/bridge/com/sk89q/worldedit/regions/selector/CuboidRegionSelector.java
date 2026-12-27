// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions.selector;

import com.sk89q.worldedit.IncompleteRegionException;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.CuboidRegion;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.regions.RegionSelector;
import com.sk89q.worldedit.regions.selector.limit.SelectorLimits;
import com.sk89q.worldedit.world.World;
import java.util.Objects;

/** Keep the clicked corners separate from the bounds until learnChanges(). */
public class CuboidRegionSelector implements RegionSelector {
    protected transient BlockVector3 position1;
    protected transient BlockVector3 position2;
    protected transient CuboidRegion region;

    public CuboidRegionSelector() { this((World) null); }

    public CuboidRegionSelector(World world) {
        region = new CuboidRegion(world, BlockVector3.ZERO, BlockVector3.ZERO);
    }

    public CuboidRegionSelector(World world, BlockVector3 first, BlockVector3 second) {
        this(world);
        position1 = Objects.requireNonNull(first);
        position2 = Objects.requireNonNull(second);
        region.setPos1(first);
        region.setPos2(second);
    }

    public CuboidRegionSelector(RegionSelector previous) {
        this(previous.getIncompleteRegion().getWorld());
        if (previous instanceof CuboidRegionSelector cuboid) {
            position1 = cuboid.position1;
            position2 = cuboid.position2;
        } else {
            try {
                Region shape = previous.getRegion();
                position1 = shape.getMinimumPoint();
                position2 = shape.getMaximumPoint();
            } catch (IncompleteRegionException incomplete) {
                return;
            }
        }
        region.setPos1(position1);
        region.setPos2(position2);
    }

    public World getWorld() { return region.getWorld(); }
    public void setWorld(World world) { region.setWorld(world); }
    public String getTypeName() { return "cuboid"; }
    public boolean isDefined() { return position1 != null && position2 != null; }
    public long getVolume() { return isDefined() ? region.getVolume() : -1; }
    public CuboidRegion getIncompleteRegion() { return region; }

    public boolean selectPrimary(BlockVector3 point, SelectorLimits limits) {
        if (Objects.requireNonNull(point).equals(position1)) return false;
        position1 = point;
        region.setPos1(point);
        return true;
    }

    public boolean selectSecondary(BlockVector3 point, SelectorLimits limits) {
        if (Objects.requireNonNull(point).equals(position2)) return false;
        position2 = point;
        region.setPos2(point);
        return true;
    }

    public BlockVector3 getPrimaryPosition() throws IncompleteRegionException {
        if (position1 == null) throw new IncompleteRegionException();
        return position1;
    }

    public CuboidRegion getRegion() throws IncompleteRegionException {
        if (!isDefined()) throw new IncompleteRegionException();
        return region;
    }

    public void learnChanges() {
        position1 = region.getPos1();
        position2 = region.getPos2();
    }

    public void clear() {
        position1 = null;
        position2 = null;
        region.setPos1(BlockVector3.ZERO);
        region.setPos2(BlockVector3.ZERO);
    }
}
