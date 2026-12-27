// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.blocks.BaseItem;
import com.sk89q.worldedit.blocks.BaseItemStack;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.internal.util.DeprecationUtil;
import com.sk89q.worldedit.internal.util.NonAbstractForCompatibility;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.registry.Keyed;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.SideEffect;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.util.TreeGenerator;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.generation.ConfiguredFeatureType;
import com.sk89q.worldedit.world.generation.StructureType;
import com.sk89q.worldedit.world.generation.TreeType;
import com.sk89q.worldedit.world.weather.WeatherType;
import java.nio.file.Path;
import java.util.Set;

public interface World extends Extent, Keyed {
    String getName();
    Path getStoragePath();
    int getMinY();
    int getMaxY();
    boolean isValid();
    int getBlockLightLevel(BlockVector3 position);
    boolean clearContainerBlockContents(BlockVector3 position);
    BlockVector3 getSpawnPosition();
    Mask createLiquidMask();
    boolean useItem(BlockVector3 position, BaseItem item, Direction face);
    void dropItem(Vector3 position, BaseItemStack item, int count);
    void dropItem(Vector3 position, BaseItemStack item);
    void simulateBlockMine(BlockVector3 position);

    default boolean canPlaceAt(BlockVector3 position, BlockState state) { return true; }

    default boolean regenerate(Region region, EditSession session) {
        return regenerate(region, session, RegenOptions.builder().build());
    }

    default boolean regenerate(Region region, Extent extent) {
        return regenerate(region, extent, RegenOptions.builder().build());
    }

    @NonAbstractForCompatibility(delegateName = "regenerate", delegateParams = {Region.class, EditSession.class})
    default boolean regenerate(Region region, Extent extent, RegenOptions options) {
        DeprecationUtil.checkDelegatingOverride(getClass());
        if (extent instanceof EditSession session) return regenerate(region, session);
        throw new UnsupportedOperationException("This World class (" + getClass().getName()
            + ") does not implement the general Extent variant of this method");
    }

    @Deprecated
    default boolean generateTree(TreeGenerator.TreeType type, EditSession session, BlockVector3 position)
            throws MaxChangedBlocksException {
        return false;
    }

    boolean generateTree(TreeType type, EditSession session, BlockVector3 position) throws MaxChangedBlocksException;
    default boolean generateFeature(ConfiguredFeatureType type, EditSession session, BlockVector3 position) {
        return false;
    }
    default boolean generateStructure(StructureType type, EditSession session, BlockVector3 position) {
        return false;
    }

    void checkLoadedChunk(BlockVector3 position);
    @Deprecated void fixAfterFastMode(Iterable<BlockVector2> chunks);
    void sendBiomeUpdates(Iterable<BlockVector2> chunks);
    @Deprecated void fixLighting(Iterable<BlockVector2> chunks);
    @Deprecated boolean playEffect(Vector3 position, int type, int data);
    @Deprecated boolean queueBlockBreakEffect(Platform server, BlockVector3 point, BlockType type, double priority);

    WeatherType getWeather();
    long getRemainingWeatherDuration();
    void setWeather(WeatherType type);
    void setWeather(WeatherType type, long duration);

    @Override boolean equals(Object other);
    @Override int hashCode();

    <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 position, B block, SideEffectSet effects)
        throws WorldEditException;

    Set<SideEffect> applySideEffects(BlockVector3 position, BlockState previous, SideEffectSet effects)
        throws WorldEditException;

    @Deprecated
    default <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 position, B block, boolean notifyAndLight)
            throws WorldEditException {
        return setBlock(position, block, notifyAndLight ? SideEffectSet.defaults() : SideEffectSet.none());
    }

    @Deprecated
    default boolean notifyAndLightBlock(BlockVector3 position, BlockState previous) throws WorldEditException {
        return !applySideEffects(position, previous, SideEffectSet.defaults()).isEmpty();
    }
}
