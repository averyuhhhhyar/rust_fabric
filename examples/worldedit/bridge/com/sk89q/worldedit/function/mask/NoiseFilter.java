// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.noise.NoiseGenerator;
import java.util.Objects;

public class NoiseFilter extends AbstractMask {
    private double density;
    private NoiseGenerator source;

    public NoiseFilter(NoiseGenerator generator, double density) {
        this.density = validated(density);
        source = generator;
    }

    private static double validated(double value) {
        if (!(value >= 0)) throw new IllegalArgumentException("density must be >= 0");
        if (!(value <= 1)) throw new IllegalArgumentException("density must be <= 1");
        return value;
    }

    public void setDensity(double value) { density = validated(value); }
    public double getDensity() { return density; }
    public void setNoiseGenerator(NoiseGenerator generator) { source = Objects.requireNonNull(generator); }
    public NoiseGenerator getNoiseGenerator() { return source; }

    @Override public boolean test(BlockVector3 point) { return source.noise(point.toVector3()) <= density; }

    @Override public Mask2D toMask2D() { return new NoiseFilter2D(getNoiseGenerator(), getDensity()); }
}
