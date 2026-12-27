// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.world;

import com.sk89q.worldedit.extent.AbstractDelegateExtent;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.biome.BiomeType;

/** Legacy forwarding type retained for callers linking the concrete override. */
@Deprecated
public class BiomeQuirkExtent extends AbstractDelegateExtent {
    public BiomeQuirkExtent(Extent extent) { super(extent); }

    @Override public boolean setBiome(BlockVector3 position, BiomeType biome) {
        return super.setBiome(position, biome);
    }
}
