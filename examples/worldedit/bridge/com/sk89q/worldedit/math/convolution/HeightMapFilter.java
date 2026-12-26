// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.math.convolution;

import java.util.Objects;

public class HeightMapFilter {
    private Kernel kernel;

    public HeightMapFilter(Kernel kernel) {
        this.kernel = Objects.requireNonNull(kernel);
    }

    public HeightMapFilter(int width, int height, float[] data) {
        this(new Kernel(width, height, data));
    }

    public Kernel getKernel() { return kernel; }

    public void setKernel(Kernel kernel) {
        this.kernel = Objects.requireNonNull(kernel);
    }

    public int[] filter(int[] input, int width, int height) {
        return filter(input, width, height, 0.5F);
    }

    public int[] filter(int[] input, int width, int height, float offset) {
        return kernel.apply(input, width, height, offset);
    }

    public float[] filter(float[] input, int width, int height, float offset) {
        return kernel.apply(input, width, height, offset);
    }
}
