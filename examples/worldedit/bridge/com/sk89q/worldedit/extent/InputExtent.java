// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent;

import com.sk89q.worldedit.internal.util.DeprecationUtil;
import com.sk89q.worldedit.internal.util.NonAbstractForCompatibility;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;

/** Read a state, its optional block entity, or the biome in this extent. */
public interface InputExtent {
    BlockState getBlock(BlockVector3 position);
    BaseBlock getFullBlock(BlockVector3 position);

    @Deprecated
    default BiomeType getBiome(BlockVector2 position) {
        return getBiome(position.toBlockVector3());
    }

    @NonAbstractForCompatibility(delegateName = "getBiome", delegateParams = {BlockVector2.class})
    default BiomeType getBiome(BlockVector3 position) {
        DeprecationUtil.checkDelegatingOverride(getClass());
        return getBiome(position.toBlockVector2());
    }
}
