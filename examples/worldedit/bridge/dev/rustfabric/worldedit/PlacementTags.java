// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import net.minecraft.tags.BlockTags;
import net.minecraft.world.level.block.Block;

/** Report live placement categories once per distinct state per multi-stage batch. */
public final class PlacementTags {
    private PlacementTags() {}

    public static int categories(int id) {
        var state = Block.stateById(id);
        if (state.isAir()) return -1;
        if (state.is(BlockTags.DOORS) || state.is(BlockTags.BANNERS) || state.is(BlockTags.SIGNS)) return 3;
        if (state.is(BlockTags.SAPLINGS) || state.is(BlockTags.FLOWER_POTS) || state.is(BlockTags.BUTTONS)
                || state.is(BlockTags.ANVIL) || state.is(BlockTags.WOODEN_PRESSURE_PLATES)
                || state.is(BlockTags.WOOL_CARPETS) || state.is(BlockTags.RAILS)
                || state.is(BlockTags.BEDS) || state.is(BlockTags.SMALL_FLOWERS)) return 2;
        return 0;
    }
}
