// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.pattern;

import com.sk89q.worldedit.internal.util.DeprecationUtil;
import com.sk89q.worldedit.internal.util.NonAbstractForCompatibility;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.biome.BiomeType;

public interface BiomePattern {
    @Deprecated
    default BiomeType apply(BlockVector2 position) {
        return applyBiome(position.toBlockVector3());
    }

    @NonAbstractForCompatibility(delegateName = "apply", delegateParams = { BlockVector2.class })
    default BiomeType applyBiome(BlockVector3 position) {
        DeprecationUtil.checkDelegatingOverride(getClass());
        return apply(position.toBlockVector2());
    }
}
