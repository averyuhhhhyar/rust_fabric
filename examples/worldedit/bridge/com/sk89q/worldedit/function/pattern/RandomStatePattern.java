// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.pattern;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.FuzzyBlockState;
import java.util.List;
import java.util.Random;

/** Capture the matching states before a caller can change the source registry. */
public class RandomStatePattern implements Pattern {
    private final Random random = new Random();
    private final List<BaseBlock> choices;

    public RandomStatePattern(FuzzyBlockState state) {
        choices = state.getBlockType().getAllStates().stream().filter(state::equalsFuzzy)
            .map(BlockState::toBaseBlock).toList();
    }

    @Override public BaseBlock applyBlock(BlockVector3 position) {
        return choices.get(random.nextInt(choices.size()));
    }
}
