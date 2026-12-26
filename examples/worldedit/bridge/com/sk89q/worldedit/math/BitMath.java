// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.math;

/** WorldEdit's signed X:26, Z:26, Y:12 layout, in order from the low bit. */
public final class BitMath {
    private BitMath() {}

    public static int mask(int bits) {
        return (1 << bits) - 1;
    }

    public static int fixSign(int value, int bits) {
        int shift = Integer.SIZE - bits;
        return value << shift >> shift;
    }

    public static int extractSigned(long word, int shift, int bits) {
        return fixSign((int) (word >> shift) & mask(bits), bits);
    }

    public static int unpackX(long word) { return extractSigned(word, 0, 26); }
    public static int unpackZ(long word) { return extractSigned(word, 26, 26); }
    public static int unpackY(long word) { return extractSigned(word, 52, 12); }
}
