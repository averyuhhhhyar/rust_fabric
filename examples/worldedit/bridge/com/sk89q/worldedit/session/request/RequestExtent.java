// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.session.request;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.entity.Entity;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import java.util.List;

/** Resolve the active request on every operation, including inside a nested callback. */
public class RequestExtent implements Extent {
    protected Extent getExtent() {
        var request = Request.request();
        var session = request.getEditSession();
        return session == null ? request.getWorld() : session;
    }

    @Override public BlockVector3 getMinimumPoint() { return getExtent().getMinimumPoint(); }
    @Override public BlockVector3 getMaximumPoint() { return getExtent().getMaximumPoint(); }
    @Override public List<? extends Entity> getEntities() { return getExtent().getEntities(); }
    @Override public List<? extends Entity> getEntities(Region region) { return getExtent().getEntities(region); }
    @Override public Entity createEntity(Location location, BaseEntity entity) {
        return getExtent().createEntity(location, entity);
    }

    @Override public BlockState getBlock(BlockVector3 position) { return getExtent().getBlock(position); }
    @Override public BaseBlock getFullBlock(BlockVector3 position) { return getExtent().getFullBlock(position); }
    @Override public BiomeType getBiome(BlockVector3 position) { return getExtent().getBiome(position); }
    @Override public boolean setBiome(BlockVector3 position, BiomeType biome) {
        return getExtent().setBiome(position, biome);
    }

    @Override public <T extends BlockStateHolder<T>> boolean setBlock(BlockVector3 position, T block)
            throws WorldEditException {
        return getExtent().setBlock(position, block);
    }

    @Override public Operation commit() { return getExtent().commit(); }
}
