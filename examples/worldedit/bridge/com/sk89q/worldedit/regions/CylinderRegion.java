// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions;

import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector2;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.math.geom.Polygons;
import com.sk89q.worldedit.regions.iterator.FlatRegion3DIterator;
import com.sk89q.worldedit.regions.iterator.FlatRegionIterator;
import com.sk89q.worldedit.world.World;
import dev.rustfabric.worldedit.RoundGeometry;
import java.util.Iterator;
import java.util.List;
import java.util.Objects;

public class CylinderRegion extends AbstractRegion implements FlatRegion {
    private BlockVector2 center;
    private Vector2 radius;
    private int floor;
    private int ceiling;
    private boolean hasHeight;

    public CylinderRegion() { this((World) null); }

    public CylinderRegion(World world) {
        this(world, BlockVector3.ZERO, Vector2.ZERO, 0, 0);
        hasHeight = false;
    }

    @SuppressWarnings("this-escape")
    public CylinderRegion(World world, BlockVector3 center, Vector2 radius, int minY, int maxY) {
        super(world);
        setCenter(center.toBlockVector2());
        setRadius(radius);
        floor = minY;
        ceiling = maxY;
        hasHeight = true;
    }

    public CylinderRegion(BlockVector3 center, Vector2 radius, int minY, int maxY) {
        this(null, center, radius, minY, maxY);
    }

    public CylinderRegion(CylinderRegion other) {
        this(other.world, other.getCenter().toBlockPoint(), other.getRadius(), other.floor, other.ceiling);
        hasHeight = other.hasHeight;
    }

    public static CylinderRegion createRadius(Extent extent, BlockVector3 center, double radius) {
        Objects.requireNonNull(extent);
        Objects.requireNonNull(center);
        return new CylinderRegion(center, Vector2.at(radius, radius),
            extent.getMinimumPoint().y(), extent.getMaximumPoint().y());
    }

    @Override public CylinderRegion clone() { return (CylinderRegion) super.clone(); }
    @Override public Vector3 getCenter() { return center.toVector3((floor + ceiling) / 2.0); }
    public void setCenter(BlockVector2 point) { center = point; }
    public Vector2 getRadius() { return radius.subtract(0.5, 0.5); }
    public void setRadius(Vector2 value) { radius = value.add(0.5, 0.5); }
    public void extendRadius(Vector2 minimum) { setRadius(minimum.getMaximum(getRadius())); }

    @Override public int getMinimumY() { return floor; }
    @Override public int getMaximumY() { return ceiling; }
    public void setMinimumY(int y) { floor = y; hasHeight = true; }
    public void setMaximumY(int y) { ceiling = y; hasHeight = true; }

    public boolean setY(int y) {
        if (!hasHeight) {
            floor = ceiling = y;
            hasHeight = true;
        } else if (y < floor) {
            floor = y;
        } else if (y > ceiling) {
            ceiling = y;
        } else {
            return false;
        }
        return true;
    }

    @Override public BlockVector3 getMinimumPoint() {
        return center.toVector2().subtract(getRadius()).toVector3(floor).toBlockPoint();
    }
    @Override public BlockVector3 getMaximumPoint() {
        return center.toVector2().add(getRadius()).toVector3(ceiling).toBlockPoint();
    }
    @Override public int getWidth() { return (int) (radius.x() * 2); }
    @Override public int getLength() { return (int) (radius.z() * 2); }
    @Override public int getHeight() { return ceiling - floor + 1; }
    @Override public long getVolume() { return RoundShape.volume(radius.x(), getHeight(), radius.z(), true); }

    @Override public boolean contains(BlockVector3 point) {
        return point.y() >= floor && point.y() <= ceiling && RoundGeometry.contains(
            point.x() - center.x(), 0, point.z() - center.z(), radius.x(), 1, radius.z());
    }

    @Override public void expand(BlockVector3... steps) throws RegionOperationException { resize(false, steps); }
    @Override public void contract(BlockVector3... steps) throws RegionOperationException { resize(true, steps); }

    private void resize(boolean contract, BlockVector3[] steps) throws RegionOperationException {
        var shape = RoundShape.resize(center.toBlockVector3(floor), ceiling, radius.toVector3(), true, contract, steps);
        center = shape.center().toBlockVector2();
        radius = shape.radius().toVector2();
        floor = shape.center().y();
        ceiling = shape.ceiling();
    }

    @Override public void shift(BlockVector3 delta) {
        center = center.add(delta.toBlockVector2());
        floor += delta.y();
        ceiling += delta.y();
    }

    @Override public Iterable<BlockVector2> asFlatRegion() { return () -> new FlatRegionIterator(this); }
    @Override public Iterator<BlockVector3> iterator() { return new FlatRegion3DIterator(this); }
    @Override public List<BlockVector2> polygonize(int limit) {
        return Polygons.polygonizeCylinder(center, radius, limit);
    }
    @Override public String toString() { return center + " - " + radius + "(" + floor + ", " + ceiling + ")"; }
}
