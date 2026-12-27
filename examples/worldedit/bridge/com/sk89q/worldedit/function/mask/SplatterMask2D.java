// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.math.BlockVector2;
import dev.rustfabric.worldedit.Splatter;
import java.util.concurrent.ThreadLocalRandom;

public class SplatterMask2D extends AbstractMask2D {
    private final BlockVector2 center;
    private final double decay;
    private final double size;

    public SplatterMask2D(BlockVector2 center, double decay, double size) {
        SplatterMask.checkDecay(decay);
        this.center = center;
        this.decay = decay;
        this.size = size;
    }

    @Override public boolean test(BlockVector2 point) {
        return Splatter.accepts(point.distanceSq(center), size, decay, ThreadLocalRandom.current().nextDouble());
    }
}
