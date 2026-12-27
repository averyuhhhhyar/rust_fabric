// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.internal.util.DeprecationUtil;
import com.sk89q.worldedit.internal.util.NonAbstractForCompatibility;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BlockStateHolder;

public interface OutputExtent {
    <T extends BlockStateHolder<T>> boolean setBlock(BlockVector3 position, T block) throws WorldEditException;

    @Deprecated
    default boolean fullySupports3DBiomes() { return true; }

    @Deprecated
    default boolean setBiome(BlockVector2 position, BiomeType biome) {
        return setBiome(position.toBlockVector3(), biome);
    }

    // The pinned setBiome guard checks the 3-D overload, unlike getBiome.
    @NonAbstractForCompatibility(delegateName = "setBiome", delegateParams = {BlockVector3.class, BiomeType.class})
    default boolean setBiome(BlockVector3 position, BiomeType biome) {
        DeprecationUtil.checkDelegatingOverride(getClass());
        return setBiome(position.toBlockVector2(), biome);
    }

    /** Return work still to be committed, or null if complete. */
    Operation commit();
}
