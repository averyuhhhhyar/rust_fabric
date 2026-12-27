// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.entity.Entity;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.function.operation.OperationQueue;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import java.util.List;
import java.util.Objects;

/** Synchronous forwarding. Retain the delegate's exceptions, locations and object identity. */
public abstract class AbstractDelegateExtent implements Extent {
    private final Extent extent;

    protected AbstractDelegateExtent(Extent extent) {
        this.extent = Objects.requireNonNull(extent);
    }

    public Extent getExtent() { return extent; }
    @Override public BlockState getBlock(BlockVector3 p) { return extent.getBlock(p); }
    @Override public BaseBlock getFullBlock(BlockVector3 p) { return extent.getFullBlock(p); }
    @Override public <T extends BlockStateHolder<T>> boolean setBlock(BlockVector3 p, T block)
            throws WorldEditException {
        return extent.setBlock(p, block);
    }

    @Override public Entity createEntity(Location location, BaseEntity entity) {
        return extent.createEntity(location, entity);
    }

    @Override public List<? extends Entity> getEntities() { return extent.getEntities(); }
    @Override public List<? extends Entity> getEntities(Region region) { return extent.getEntities(region); }
    @Override public BiomeType getBiome(BlockVector3 p) { return extent.getBiome(p); }
    @Override public boolean setBiome(BlockVector3 p, BiomeType biome) { return extent.setBiome(p, biome); }
    @Override public BlockVector3 getMinimumPoint() { return extent.getMinimumPoint(); }
    @Override public BlockVector3 getMaximumPoint() { return extent.getMaximumPoint(); }

    protected Operation commitBefore() { return null; }

    @Override public final Operation commit() {
        Operation first = commitBefore();
        Operation next = extent.commit();
        if (first == null) return next;
        if (next == null) return first;
        return new OperationQueue(first, next);
    }
}
