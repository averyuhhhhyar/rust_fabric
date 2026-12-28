// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions;

import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.math.transform.Transform;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.World;
import java.util.ArrayList;
import java.util.Iterator;
import java.util.List;
import java.util.Objects;

/** A live view. User transforms can be stateful, including while iterating. */
public class TransformRegion extends AbstractRegion {
    private final Region region;
    private Transform transform;

    public TransformRegion(Region region, Transform transform) { this(null, region, transform); }

    public TransformRegion(World world, Region region, Transform transform) {
        super(world);
        this.region = Objects.requireNonNull(region);
        this.transform = Objects.requireNonNull(transform);
    }

    public Region getRegion() { return region; }
    public Transform getTransform() { return transform; }
    public void setTransform(Transform transform) { this.transform = Objects.requireNonNull(transform); }

    // WorldEdit maps the two endpoints separately, even for reflections.
    @Override public BlockVector3 getMinimumPoint() {
        return transform.apply(region.getMinimumPoint().toVector3()).toBlockPoint();
    }

    @Override public BlockVector3 getMaximumPoint() {
        return transform.apply(region.getMaximumPoint().toVector3()).toBlockPoint();
    }

    @Override public Vector3 getCenter() { return transform.apply(region.getCenter()); }
    @Override public long getVolume() { return region.getVolume(); }
    @Override public int getWidth() { return getMaximumPoint().subtract(getMinimumPoint()).x() + 1; }
    @Override public int getHeight() { return getMaximumPoint().subtract(getMinimumPoint()).y() + 1; }
    @Override public int getLength() { return getMaximumPoint().subtract(getMinimumPoint()).z() + 1; }

    private static RegionOperationException unsupported(String action) {
        return new RegionOperationException(TranslatableComponent.of("worldedit.selection.transform.error.cannot-" + action));
    }

    @Override public void expand(BlockVector3... changes) throws RegionOperationException { throw unsupported("expand"); }
    @Override public void contract(BlockVector3... changes) throws RegionOperationException { throw unsupported("contract"); }
    @Override public void shift(BlockVector3 change) throws RegionOperationException { throw unsupported("change"); }

    @Override public boolean contains(BlockVector3 point) {
        return region.contains(transform.inverse().apply(point.toVector3()).toBlockPoint());
    }

    @Override public List<BlockVector2> polygonize(int maxPoints) {
        var result = new ArrayList<BlockVector2>();
        for (var point : region.polygonize(maxPoints)) {
            result.add(transform.apply(point.toVector3(0)).toVector2().toBlockPoint());
        }
        return result;
    }

    @Override public Iterator<BlockVector3> iterator() {
        var source = region.iterator();
        return new Iterator<>() {
            @Override public boolean hasNext() { return source.hasNext(); }
            @Override public BlockVector3 next() {
                var point = source.next();
                return point == null ? null : transform.apply(point.toVector3()).toBlockPoint();
            }
            @Override public void remove() { source.remove(); }
        };
    }
}
