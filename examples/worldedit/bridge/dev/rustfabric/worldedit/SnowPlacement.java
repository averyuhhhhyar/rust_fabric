// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import net.minecraft.core.BlockPos;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.level.block.Blocks;

/** The live CoreMcWorld.canPlaceAt check for a batch of new snow layers. */
public final class SnowPlacement {
    private SnowPlacement() {
    }

    public static void check(ServerLevel level, int[] xyz) {
        if (xyz.length % 3 != 0 || xyz.length > 3 * 65536) {
            throw new IllegalArgumentException("Expected XYZ triples");
        }
        var snow = Blocks.SNOW.defaultBlockState();
        var pos = new BlockPos.MutableBlockPos();
        // Return one decision per point at the front of the scratch array.
        for (int i = 0; i < xyz.length; i += 3) {
            pos.set(xyz[i], xyz[i + 1], xyz[i + 2]);
            xyz[i / 3] = snow.canSurvive(level, pos) ? 1 : 0;
        }
    }
}
