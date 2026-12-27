// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions;

import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.storage.ChunkStore;
import dev.rustfabric.worldedit.RoundGeometry;
import java.util.HashSet;
import java.util.Set;

public class EllipsoidRegion extends AbstractRegion {
    private BlockVector3 center;
    private Vector3 radius;

    @SuppressWarnings("this-escape")
    public EllipsoidRegion(World world, BlockVector3 center, Vector3 radius) {
        super(world);
        this.center = center;
        setRadius(radius);
    }

    public EllipsoidRegion(BlockVector3 center, Vector3 radius) { this(null, center, radius); }
    public EllipsoidRegion(EllipsoidRegion other) { this(other.world, other.center, other.getRadius()); }

    @Override public EllipsoidRegion clone() { return (EllipsoidRegion) super.clone(); }
    @Override public Vector3 getCenter() { return center.toVector3(); }
    public void setCenter(BlockVector3 point) { center = point; }
    public Vector3 getRadius() { return radius.subtract(0.5, 0.5, 0.5); }
    public void setRadius(Vector3 value) { radius = value.add(0.5, 0.5, 0.5); }
    public void extendRadius(Vector3 minimum) { setRadius(minimum.getMaximum(getRadius())); }

    @Override public BlockVector3 getMinimumPoint() { return center.toVector3().subtract(getRadius()).toBlockPoint(); }
    @Override public BlockVector3 getMaximumPoint() { return center.toVector3().add(getRadius()).toBlockPoint(); }
    @Override public int getWidth() { return (int) (radius.x() * 2); }
    @Override public int getHeight() { return (int) (radius.y() * 2); }
    @Override public int getLength() { return (int) (radius.z() * 2); }
    @Override public long getVolume() { return RoundShape.volume(radius.x(), radius.y(), radius.z(), false); }
    @Override public boolean contains(BlockVector3 point) {
        return RoundGeometry.contains(point.x() - center.x(), point.y() - center.y(), point.z() - center.z(),
            radius.x(), radius.y(), radius.z());
    }

    @Override public void shift(BlockVector3 delta) { center = center.add(delta); }
    @Override public void expand(BlockVector3... steps) throws RegionOperationException { resize(false, steps); }
    @Override public void contract(BlockVector3... steps) throws RegionOperationException { resize(true, steps); }

    private void resize(boolean contract, BlockVector3[] steps) throws RegionOperationException {
        var shape = RoundShape.resize(center, 0, radius, false, contract, steps);
        center = shape.center();
        radius = shape.radius();
    }

    @Override public Set<BlockVector2> getChunks() {
        // The widest plane is through the center. Match X-major callback
        // order, including for subclasses with their own membership test.
        var chunks = new HashSet<BlockVector2>();
        var low = getMinimumPoint();
        var high = getMaximumPoint();
        int y = center.y();
        var bounds = new RegionPages(BlockVector3.at(low.z(), y, low.x()), BlockVector3.at(high.z(), y, high.x()));
        while (bounds.hasNext()) {
            var cell = bounds.next();
            var point = BlockVector3.at(cell.z(), y, cell.x());
            if (contains(point)) chunks.add(point.toBlockVector2().shr(ChunkStore.CHUNK_SHIFTS));
        }
        return chunks;
    }

    @Override public String toString() { return center + " - " + getRadius(); }
}
