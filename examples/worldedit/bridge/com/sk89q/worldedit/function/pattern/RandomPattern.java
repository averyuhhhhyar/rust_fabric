// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.pattern;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BaseBlock;
import dev.rustfabric.worldedit.PatternSampling;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import java.util.Random;

/** Each insertion is a separate choice, even for duplicate patterns and zero weights. */
public class RandomPattern extends AbstractPattern {
    private final Random random = new Random();
    private final List<Pattern> patterns = new ArrayList<>();
    private final List<Double> weights = new ArrayList<>();
    private double[] cutoffs;
    private boolean sorted;

    public void add(Pattern pattern, double chance) {
        patterns.add(Objects.requireNonNull(pattern));
        weights.add(chance);
        cutoffs = null;
    }

    @Override
    public BaseBlock applyBlock(BlockVector3 position) {
        if (cutoffs == null) {
            double[] next = weights.stream().mapToDouble(Double::doubleValue).toArray();
            sorted = PatternSampling.bins(next);
            cutoffs = next;
        }
        int index = PatternSampling.pick(cutoffs, sorted, random.nextDouble());
        if (index < 0) throw new RuntimeException("ProportionalFillPattern");
        return patterns.get(index).applyBlock(position);
    }
}
