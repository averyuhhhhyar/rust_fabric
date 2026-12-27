// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import java.util.Objects;

@SuppressWarnings("overloads")
public final class Masks {
    private Masks() {}

    private enum Constant implements Mask, Mask2D {
        YES, NO;
        @Override public boolean test(BlockVector2 point) { return this == YES; }
        @Override public boolean test(BlockVector3 point) { return this == YES; }
        @Override public Mask2D toMask2D() { return this; }
        Constant inverse() { return this == YES ? NO : YES; }
    }

    private record Inverted(Mask original) implements Mask {
        @Override public boolean test(BlockVector3 point) { return !original.test(point); }
        @Override public Mask2D toMask2D() {
            Mask2D column = original.toMask2D();
            return column == null ? null : negate(column);
        }
    }

    private record InvertedColumn(Mask2D original) implements Mask2D {
        @Override public boolean test(BlockVector2 point) { return !original.test(point); }
    }

    public static Mask alwaysTrue() { return Constant.YES; }
    public static Mask2D alwaysTrue2D() { return Constant.YES; }

    public static Mask memoize(Mask mask) { return new MaskMemoizer(Objects.requireNonNull(mask)); }
    public static Mask2D memoize(Mask2D mask) { return new MaskMemoizer2D(Objects.requireNonNull(mask)); }

    public static Mask negate(Mask mask) {
        if (mask instanceof Constant constant) return constant.inverse();
        if (mask instanceof Inverted inverted) return inverted.original();
        return new Inverted(Objects.requireNonNull(mask));
    }

    public static Mask2D negate(Mask2D mask) {
        if (mask instanceof Constant constant) return constant.inverse();
        if (mask instanceof InvertedColumn inverted) return inverted.original();
        return new InvertedColumn(Objects.requireNonNull(mask));
    }

    public static Mask asMask(Mask2D mask) {
        return new AbstractMask() {
            @Override public boolean test(BlockVector3 point) { return mask.test(point.toBlockVector2()); }
            @Override public Mask2D toMask2D() { return mask; }
        };
    }
}
