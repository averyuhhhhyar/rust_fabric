// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import net.minecraft.tags.BlockTags;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;

/** Resolve live datapack membership once per distinct state per click. */
public final class TreeBlocks {
    private TreeBlocks() {}

    public static int kind(int id) {
        var state = Block.stateById(id);
        var block = state.getBlock();
        if (state.isAir() || block == Blocks.SNOW) return 0;
        if (state.is(BlockTags.LEAVES) || block == Blocks.VINE) return 1;
        if (state.is(BlockTags.LOGS) || block == Blocks.RED_MUSHROOM_BLOCK
                || block == Blocks.BROWN_MUSHROOM_BLOCK || block == Blocks.MUSHROOM_STEM) return 2;
        return 3;
    }
}
