// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.session.request;

import com.sk89q.worldedit.IncompleteRegionException;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.regions.NullRegion;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.regions.RegionOperationException;
import com.sk89q.worldedit.world.World;
import java.util.Iterator;
import java.util.List;
import java.util.Set;

/** Resolve the current selection at use time, including after a selector replacement. */
public class RequestSelection implements Region {
    protected Region getRegion() {
        var request = Request.request();
        var session = request.getSession();
        var world = request.getWorld();
        if (session != null && world != null) {
            try {
                return session.getSelection(world);
            } catch (IncompleteRegionException incomplete) {
                return new NullRegion();
            }
        }
        return new NullRegion();
    }

    @Override public BlockVector3 getMinimumPoint() { return getRegion().getMinimumPoint(); }
    @Override public BlockVector3 getMaximumPoint() { return getRegion().getMaximumPoint(); }
    @Override public Vector3 getCenter() { return getRegion().getCenter(); }
    @Override public long getVolume() { return getRegion().getVolume(); }
    @Override public int getWidth() { return getRegion().getWidth(); }
    @Override public int getHeight() { return getRegion().getHeight(); }
    @Override public int getLength() { return getRegion().getLength(); }
    @Override public void expand(BlockVector3... changes) throws RegionOperationException {
        getRegion().expand(changes);
    }

    @Override public void contract(BlockVector3... changes) throws RegionOperationException {
        getRegion().contract(changes);
    }

    @Override public void shift(BlockVector3 change) throws RegionOperationException {
        getRegion().shift(change);
    }

    @Override public Set<BlockVector2> getChunks() { return getRegion().getChunks(); }
    @Override public Set<BlockVector3> getChunkCubes() { return getRegion().getChunkCubes(); }

    @Override public boolean contains(BlockVector3 point) { return getRegion().contains(point); }
    @Override public World getWorld() { return getRegion().getWorld(); }
    @Override public void setWorld(World world) { getRegion().setWorld(world); }
    @Override public Region clone() { return this; }
    @Override public List<BlockVector2> polygonize(int limit) { return getRegion().polygonize(limit); }
    @Override public Iterator<BlockVector3> iterator() { return getRegion().iterator(); }
}
