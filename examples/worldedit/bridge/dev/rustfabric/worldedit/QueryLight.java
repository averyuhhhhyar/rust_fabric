// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import net.minecraft.core.BlockPos;
import net.minecraft.server.level.ServerLevel;

/** The clicked block and the block above it each have a four-bit light level. */
public final class QueryLight {
    private QueryLight() {}

    public static int sample(ServerLevel level, int x, int y, int z) {
        var at = new BlockPos(x, y, z);
        return (level.getMaxLocalRawBrightness(at) << 4)
            | level.getMaxLocalRawBrightness(at.above());
    }
}
