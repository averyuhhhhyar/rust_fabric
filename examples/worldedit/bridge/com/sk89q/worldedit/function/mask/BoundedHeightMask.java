// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.math.BlockVector3;

/** Accept both endpoints, including an interval consisting of a single layer. */
public class BoundedHeightMask extends AbstractMask {
    private final int minY;
    private final int maxY;

    public BoundedHeightMask(int minY, int maxY) {
        if (minY > maxY) throw new IllegalArgumentException("minY <= maxY required");
        this.minY = minY;
        this.maxY = maxY;
    }

    @Override public boolean test(BlockVector3 vector) {
        int y = vector.y();
        return minY <= y && y <= maxY;
    }
}
