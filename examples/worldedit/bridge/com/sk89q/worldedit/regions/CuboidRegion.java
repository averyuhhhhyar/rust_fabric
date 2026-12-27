// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions;

import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.World;
import java.util.Iterator;
import java.util.Objects;

public class CuboidRegion extends AbstractRegion implements FlatRegion {
    private BlockVector3 pos1;
    private BlockVector3 pos2;

    public CuboidRegion(BlockVector3 pos1, BlockVector3 pos2) {
        this(null, pos1, pos2);
    }

    @SuppressWarnings("this-escape")
    public CuboidRegion(World world, BlockVector3 pos1, BlockVector3 pos2) {
        super(world);
        this.pos1 = Objects.requireNonNull(pos1);
        this.pos2 = Objects.requireNonNull(pos2);
        recalculate();
    }

    private void recalculate() {
        pos1 = pos1.clampY(getWorldMinY(), getWorldMaxY());
        pos2 = pos2.clampY(getWorldMinY(), getWorldMaxY());
    }

    public BlockVector3 getPos1() { return pos1; }
    public BlockVector3 getPos2() { return pos2; }
    public void setPos1(BlockVector3 point) { pos1 = point; }
    public void setPos2(BlockVector3 point) { pos2 = point; }
    public BlockVector3 getMinimumPoint() { return pos1.getMinimum(pos2); }
    public BlockVector3 getMaximumPoint() { return pos1.getMaximum(pos2); }
    public int getMinimumY() { return Math.min(pos1.y(), pos2.y()); }
    public int getMaximumY() { return Math.max(pos1.y(), pos2.y()); }
    public CuboidRegion getBoundingBox() { return this; }
    public CuboidRegion clone() { return (CuboidRegion) super.clone(); }

    public boolean contains(BlockVector3 position) {
        return position.containedWithin(getMinimumPoint(), getMaximumPoint());
    }

    public void shift(BlockVector3 change) {
        pos1 = pos1.add(change);
        pos2 = pos2.add(change);
        recalculate();
    }

    public Iterator<BlockVector3> iterator() {
        return new RegionPages(this, false, null);
    }

    public Iterable<BlockVector2> asFlatRegion() {
        return () -> RegionPages.columns(this, null);
    }

    public static CuboidRegion makeCuboid(Region region) {
        return new CuboidRegion(region.getMinimumPoint(), region.getMaximumPoint());
    }

    public static CuboidRegion fromCenter(BlockVector3 origin, int apothem) {
        Objects.requireNonNull(origin);
        if (apothem < 0) throw new IllegalArgumentException("apothem => 0 required");
        var offset = BlockVector3.ONE.multiply(apothem);
        return new CuboidRegion(origin.subtract(offset), origin.add(offset));
    }

    @Override
    public String toString() { return getMinimumPoint() + " - " + getMaximumPoint(); }
}
