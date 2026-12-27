// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.entity.Entity;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.biome.BiomeTypes;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.block.BlockTypes;
import java.util.List;

/** The empty destination used by sessions created without a world. */
public class NullExtent implements Extent {
    @Override public BlockVector3 getMinimumPoint() { return BlockVector3.ZERO; }
    @Override public BlockVector3 getMaximumPoint() { return BlockVector3.ZERO; }
    @Override public List<Entity> getEntities() { return List.of(); }
    @Override public List<Entity> getEntities(Region region) { return List.of(); }
    @Override public Entity createEntity(Location location, BaseEntity entity) { return null; }
    @Override public BlockState getBlock(BlockVector3 p) { return BlockTypes.AIR.getDefaultState(); }
    @Override public BaseBlock getFullBlock(BlockVector3 p) { return getBlock(p).toBaseBlock(); }
    @Override public BiomeType getBiome(BlockVector3 p) { return BiomeTypes.THE_VOID; }
    @Override public boolean setBiome(BlockVector3 p, BiomeType biome) { return false; }

    @Override public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 p, B block)
            throws WorldEditException {
        return false;
    }

    @Override public Operation commit() { return null; }
}
