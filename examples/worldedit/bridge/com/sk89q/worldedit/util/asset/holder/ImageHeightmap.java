// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.asset.holder;

import dev.rustfabric.worldedit.AssetColors;
import dev.rustfabric.worldedit.HeightSampler;
import java.awt.image.BufferedImage;

/** Keep only the latest requested square, sampled in WorldEdit X/Z order. */
public class ImageHeightmap {
    private final BufferedImage image;
    private volatile Square last;

    private record Square(int side, int[] sums) {}

    public ImageHeightmap(BufferedImage image) {
        this.image = image;
    }

    public double getHeightAt(int x, int y, int size) {
        var square = last;
        if (square == null || square.side() != size) square = resize(size);
        if (x < 0 || y < 0 || x >= size || y >= size) throw new ArrayIndexOutOfBoundsException();
        return square.sums()[x * size + y] / 3.0 / 255.0;
    }

    private synchronized Square resize(int size) {
        if (last != null && last.side() == size) return last;
        if (size < 1 || size > HeightSampler.MAX_SIDE) throw new IllegalArgumentException("Invalid sample size");
        int[] data = new int[size * size];
        HeightSampler.scale(image, size, data);
        if (!AssetColors.orient(data, size)) throw new IllegalArgumentException("Invalid sample grid");
        last = new Square(size, data);
        return last;
    }
}
