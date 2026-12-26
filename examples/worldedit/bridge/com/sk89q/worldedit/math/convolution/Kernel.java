// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.math.convolution;

import dev.rustfabric.worldedit.Convolution;
import java.util.Arrays;

/** Java keeps the immutable coefficient array. Rust fills generated kernels
 * and borrows the array for one complete height-map operation at a time. */
public class Kernel {
    private static final float[] EMPTY = new float[0];
    private final int width;
    private final int height;
    private final float[] weights;

    public Kernel(int width, int height, float[] data) {
        // The public API uses the JVM's signed product. A wrapped product
        // may describe fewer coefficients than the logical dimensions.
        int size = width * height;
        if (data.length < size) {
            throw new IllegalArgumentException("Data array too small (is " + data.length + " and should be " + size);
        }
        this.width = width;
        this.height = height;
        weights = Arrays.copyOf(data, size);
    }

    Kernel(int radius, boolean gaussian, double sigma) {
        width = radius * 2 + 1;
        height = width;
        weights = new float[width * height];
        if (!Convolution.kernel(radius, gaussian, sigma, weights)) {
            throw new ArrayIndexOutOfBoundsException("Invalid kernel dimensions");
        }
    }

    public final int getXOrigin() { return (width - 1) >> 1; }
    public final int getYOrigin() { return (height - 1) >> 1; }
    public final int getWidth() { return width; }
    public final int getHeight() { return height; }

    public final float[] getKernelData(float[] data) {
        if (data == null) return weights.clone();
        if (data.length < weights.length) {
            throw new IllegalArgumentException("Data array too small (should be " + weights.length
                + " but is " + data.length + " )");
        }
        System.arraycopy(weights, 0, data, 0, weights.length);
        return data;
    }

    /** Empty iteration ranges contribute only the offset. A truncated
     * positive matrix must fail before any native reads. */
    private float[] coefficients() {
        if (width <= 0 || height <= 0) return EMPTY;
        if ((long) width * height != weights.length) {
            throw new ArrayIndexOutOfBoundsException("Truncated matrix");
        }
        return weights;
    }

    final float[] apply(float[] input, int columns, int rows, float offset) {
        var output = new float[input.length];
        if (columns > 0 && rows > 0
                && !Convolution.filter(coefficients(), Math.max(0, width), input, columns, rows, offset, output)) {
            throw new ArrayIndexOutOfBoundsException("Invalid height-map dimensions");
        }
        return output;
    }

    final int[] apply(int[] input, int columns, int rows, float offset) {
        var output = new int[input.length];
        if (columns > 0 && rows > 0
                && !Convolution.blocks(coefficients(), Math.max(0, width), input, columns, rows, offset, output)) {
            throw new ArrayIndexOutOfBoundsException("Invalid height-map dimensions");
        }
        return output;
    }
}
