// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions;

import com.sk89q.worldedit.internal.util.DeprecationUtil;
import com.sk89q.worldedit.internal.util.NonAbstractForCompatibility;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.world.World;
import java.util.List;
import java.util.Set;

/** Detached region geometry. A null world means no vertical clipping. */
public interface Region extends Iterable<BlockVector3>, Cloneable {
    BlockVector3 getMinimumPoint();
    BlockVector3 getMaximumPoint();
    default CuboidRegion getBoundingBox() {
        return new CuboidRegion(getMinimumPoint(), getMaximumPoint());
    }
    Vector3 getCenter();
    @Deprecated
    default int getArea() { return (int) getVolume(); }
    @NonAbstractForCompatibility(delegateName = "getArea", delegateParams = {})
    default long getVolume() {
        DeprecationUtil.checkDelegatingOverride(getClass());
        return getArea();
    }
    int getWidth();
    int getHeight();
    int getLength();
    void expand(BlockVector3... changes) throws RegionOperationException;
    void contract(BlockVector3... changes) throws RegionOperationException;
    void shift(BlockVector3 change) throws RegionOperationException;

    Set<BlockVector2> getChunks();
    Set<BlockVector3> getChunkCubes();

    boolean contains(BlockVector3 position);
    World getWorld();
    void setWorld(World world);
    Region clone();
    List<BlockVector2> polygonize(int maxPoints);
}
