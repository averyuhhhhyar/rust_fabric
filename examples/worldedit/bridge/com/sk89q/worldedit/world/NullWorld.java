// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.entity.Entity;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.SideEffect;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.biome.BiomeTypes;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.block.BlockTypes;
import java.util.Collections;
import java.util.List;
import java.util.Set;

/** The empty WorldEdit extent returned when an entity no longer has a live world. */
public class NullWorld extends AbstractWorld {
    private static final NullWorld INSTANCE = new NullWorld();

    protected NullWorld() {}

    public static NullWorld getInstance() { return INSTANCE; }

    @Override public String getName() { return "null"; }
    @Override public String id() { return "null"; }
    @Override public int getMinY() { return 0; }
    @Override public int getMaxY() { return 255; }
    @Override public boolean isValid() { return true; }
    @Override public BlockState getBlock(BlockVector3 position) { return BlockTypes.AIR.getDefaultState(); }
    @Override public BaseBlock getFullBlock(BlockVector3 position) { return getBlock(position).toBaseBlock(); }
    @Override public BiomeType getBiome(BlockVector3 position) { return BiomeTypes.THE_VOID; }
    @Override public boolean setBiome(BlockVector3 position, BiomeType biome) { return false; }
    @Override public List<Entity> getEntities(Region region) { return Collections.emptyList(); }
    @Override public List<Entity> getEntities() { return Collections.emptyList(); }
    @Override public Entity createEntity(Location location, BaseEntity entity) { return null; }

    @Override
    public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 position, B block, SideEffectSet effects)
            throws WorldEditException {
        return false;
    }

    @Override
    public Set<SideEffect> applySideEffects(BlockVector3 position, BlockState previous, SideEffectSet effects)
            throws WorldEditException {
        return Set.of();
    }

    @Override public int getBlockLightLevel(BlockVector3 position) { return 0; }
    @Override public boolean clearContainerBlockContents(BlockVector3 position) { return false; }
    @Override public BlockVector3 getSpawnPosition() { return BlockVector3.ZERO; }
}
