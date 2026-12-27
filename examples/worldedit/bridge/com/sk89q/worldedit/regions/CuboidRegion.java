// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions;

import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.storage.ChunkStore;
import dev.rustfabric.worldedit.RegionResize;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.Iterator;
import java.util.Objects;
import java.util.Set;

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

    public Region getFaces() { return boundary(true); }
    public Region getWalls() { return boundary(false); }

    private Region boundary(boolean caps) {
        var min = getMinimumPoint();
        var max = getMaximumPoint();
        var faces = new ArrayList<Region>(6);
        faces.add(new CuboidRegion(pos1.withX(min.x()), pos2.withX(min.x())));
        faces.add(new CuboidRegion(pos1.withX(max.x()), pos2.withX(max.x())));
        faces.add(new CuboidRegion(pos1.withZ(min.z()), pos2.withZ(min.z())));
        faces.add(new CuboidRegion(pos1.withZ(max.z()), pos2.withZ(max.z())));
        if (caps) {
            faces.add(new CuboidRegion(pos1.withY(min.y()), pos2.withY(min.y())));
            faces.add(new CuboidRegion(pos1.withY(max.y()), pos2.withY(max.y())));
        }
        return new RegionIntersection(faces);
    }

    public boolean contains(BlockVector3 position) {
        return position.containedWithin(getMinimumPoint(), getMaximumPoint());
    }

    @Override public void expand(BlockVector3... changes) { resize(changes, false); }
    @Override public void contract(BlockVector3... changes) { resize(changes, true); }

    private void resize(BlockVector3[] changes, boolean contract) {
        Objects.requireNonNull(changes);
        int[] bounds = {pos1.x(), pos1.y(), pos1.z(), pos2.x(), pos2.y(), pos2.z()};
        for (var delta : changes) {
            int touched = RegionResize.adjust(bounds, delta.x(), delta.y(), delta.z(), contract);
            if (touched <= 0) throw new IllegalStateException("Invalid cuboid bounds");
            if ((touched & 1) != 0) pos1 = BlockVector3.at(bounds[0], bounds[1], bounds[2]);
            if ((touched & 2) != 0) pos2 = BlockVector3.at(bounds[3], bounds[4], bounds[5]);
        }
        recalculate();
    }

    @Override public void shift(BlockVector3 change) {
        pos1 = pos1.add(change);
        pos2 = pos2.add(change);
        recalculate();
    }

    @Override public Set<BlockVector2> getChunks() {
        var chunks = new HashSet<BlockVector2>();
        var min = getMinimumPoint().shr(ChunkStore.CHUNK_SHIFTS);
        var max = getMaximumPoint().shr(ChunkStore.CHUNK_SHIFTS);
        // A cuboid can iterate chunk coordinates directly, even at full build height.
        var bounds = new RegionPages(BlockVector3.at(min.z(), 0, min.x()), BlockVector3.at(max.z(), 0, max.x()));
        while (bounds.hasNext()) {
            var cell = bounds.next();
            chunks.add(BlockVector2.at(cell.z(), cell.x()));
        }
        return chunks;
    }

    @Override public Set<BlockVector3> getChunkCubes() {
        var chunks = new HashSet<BlockVector3>();
        var min = getMinimumPoint().shr(ChunkStore.CHUNK_SHIFTS);
        var max = getMaximumPoint().shr(ChunkStore.CHUNK_SHIFTS);
        var bounds = new RegionPages(BlockVector3.at(min.y(), min.x(), min.z()),
            BlockVector3.at(max.y(), max.x(), max.z()));
        while (bounds.hasNext()) {
            var cell = bounds.next();
            chunks.add(BlockVector3.at(cell.y(), cell.x(), cell.z()));
        }
        return chunks;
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
