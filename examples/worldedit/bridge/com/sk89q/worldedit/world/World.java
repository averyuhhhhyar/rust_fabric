// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.registry.Keyed;
import com.sk89q.worldedit.util.SideEffect;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockStateHolder;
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
