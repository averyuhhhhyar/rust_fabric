// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.generation;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.block.BlockTypes;
import dev.rustfabric.worldedit.GenerationRows;
import java.util.concurrent.ThreadLocalRandom;

/** WorldEdit-specific tree types. A null result delegates to the platform registry. */
public final class WorldEditTreeGeneration {
    private WorldEditTreeGeneration() {}

    public static Boolean handleWorldEditTrees(World world, TreeType type, EditSession session,
                                              BlockVector3 position) throws MaxChangedBlocksException {
        if (type == WorldEditTreeTypes.RANDOM) {
            // Exclude the random selector itself to avoid recursive retries.
            var choices = TreeType.REGISTRY.values().stream()
                .filter(tree -> tree != WorldEditTreeTypes.RANDOM).toArray(TreeType[]::new);
            if (choices.length == 0) return false;
            return world.generateTree(choices[ThreadLocalRandom.current().nextInt(choices.length)], session, position);
        }
        if (type != WorldEditTreeTypes.PINE) return null;

        var log = BlockTypes.OAK_LOG.getDefaultState();
        var leaves = BlockTypes.OAK_LEAVES.getDefaultState();
        int[] rows = new int[313 * 4]; // GenerationRows.pine maximum, four ints per offset.
        int count = GenerationRows.pine(rows);
        if (count <= 0 || count > rows.length / 4) throw new IllegalStateException("Invalid pine plan");
        for (int i = 0; i < count * 4; i += 4) {
            var point = position.add(rows[i], rows[i + 1], rows[i + 2]);
            int part = rows[i + 3];
            boolean changed = session.getBlock(point).getBlockType().getMaterial().isAir()
                && session.setBlock(point, part == 2 ? leaves : log);
            // Upstream reports a handled tree even when the trunk was obstructed.
            if (!changed && part == 0) break;
        }
        return true;
    }
}
