// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions;

import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.World;
import java.util.Collections;
import java.util.Iterator;
import java.util.List;
import java.util.Set;

/** An empty selection. Even its zero-valued bounds are outside this region. */
public class NullRegion implements Region {
    private World world;

    @Override public BlockVector3 getMinimumPoint() { return BlockVector3.ZERO; }
    @Override public BlockVector3 getMaximumPoint() { return BlockVector3.ZERO; }
    @Override public Vector3 getCenter() { return Vector3.ZERO; }
    @Override public long getVolume() { return 0; }
    @Override public int getWidth() { return 0; }
    @Override public int getHeight() { return 0; }
    @Override public int getLength() { return 0; }
    private static RegionOperationException immutable() {
        return new RegionOperationException(TranslatableComponent.of("worldedit.selection.null.error.immutable"));
    }

    @Override public void expand(BlockVector3... changes) throws RegionOperationException { throw immutable(); }
    @Override public void contract(BlockVector3... changes) throws RegionOperationException { throw immutable(); }
    @Override public void shift(BlockVector3 change) throws RegionOperationException { throw immutable(); }

    @Override public boolean contains(BlockVector3 point) { return false; }
    @Override public World getWorld() { return world; }
    @Override public void setWorld(World world) { this.world = world; }
    @Override public NullRegion clone() { return new NullRegion(); }
    @Override public List<BlockVector2> polygonize(int limit) { return Collections.emptyList(); }
    @Override public Iterator<BlockVector3> iterator() { return Collections.emptyIterator(); }
    public Set<BlockVector2> getChunks() { return Collections.emptySet(); }
    public Set<BlockVector3> getChunkCubes() { return Collections.emptySet(); }
}
