// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.math.BlockVector3;
import dev.rustfabric.worldedit.Splatter;
import java.util.concurrent.ThreadLocalRandom;

public class SplatterMask extends AbstractMask {
    private final BlockVector3 center;
    private final double decay;
    private final double size;

    public SplatterMask(BlockVector3 center, double decay, double size) {
        checkDecay(decay);
        this.center = center;
        this.decay = decay;
        this.size = size;
    }

    static void checkDecay(double decay) {
        if (!(decay >= 0)) throw new IllegalArgumentException("decay must be >= 0");
        if (decay > 1) throw new IllegalArgumentException("decay must be <= 1");
    }

    @Override public boolean test(BlockVector3 point) {
        return Splatter.accepts(point.distanceSq(center), size, decay, ThreadLocalRandom.current().nextDouble());
    }

    @Override public Mask2D toMask2D() {
        return new SplatterMask2D(center.toBlockVector2(), decay, size);
    }
}
