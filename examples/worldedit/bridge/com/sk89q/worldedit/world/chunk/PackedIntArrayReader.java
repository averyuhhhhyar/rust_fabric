// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.chunk;

import com.google.common.base.Preconditions;
import dev.rustfabric.worldedit.PackedSections;

/** Reads the supplied array directly so external edits remain visible. */
public class PackedIntArrayReader {
    private static final int SIZE = 4096;
    private final long[] data;
    private final int slots;

    public PackedIntArrayReader(long[] data) {
        this.data = data;
        long shape = PackedSections.layout(data.length);
        if (shape == 0) throw new ArithmeticException("/ by zero");
        slots = (int) shape;
        if (slots <= 0) throw new ArrayIndexOutOfBoundsException(
            "Index " + (slots - 1) + " out of bounds for length 64");
        int expected = (int) (shape >> 32);
        if (data.length != expected) {
            throw new IllegalStateException("Invalid packed-int array provided, should be of length " + expected);
        }
    }

    public int get(int index) {
        Preconditions.checkElementIndex(index, SIZE);
        // The original signed reciprocal for a single slot is -1.
        int word = slots == 1 ? -1 : index / slots;
        return PackedSections.element(data.length, data[word], index);
    }

    int[] decode(int length) {
        int[] indices = new int[Math.min(length, SIZE)];
        if (length > 0 && !PackedSections.expand(data, indices)) {
            throw new ArrayIndexOutOfBoundsException("Index -1 out of bounds for length " + data.length);
        }
        return indices;
    }
}
