// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import net.minecraft.core.BlockPos;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.level.block.Block;

/** Display properties of the clicked block. */
public final class QueryLight {
    private QueryLight() {}

    // A wall variant can share the standing block's translation key.
    public static String description(int state) {
        return Block.stateById(state).getBlock().getDescriptionId();
    }

    public static int sample(ServerLevel level, int x, int y, int z) {
        var at = new BlockPos(x, y, z);
        return (level.getMaxLocalRawBrightness(at) << 4)
            | level.getMaxLocalRawBrightness(at.above());
    }
}
