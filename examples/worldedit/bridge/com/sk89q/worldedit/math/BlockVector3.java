// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.math;

import java.util.Comparator;

/** JVM block coordinates retain Java int overflow and floor semantics. */
public record BlockVector3(int x, int y, int z) {
    public static final BlockVector3 ZERO = new BlockVector3(0, 0, 0);
    public static final BlockVector3 UNIT_X = new BlockVector3(1, 0, 0);
    public static final BlockVector3 UNIT_Y = new BlockVector3(0, 1, 0);
    public static final BlockVector3 UNIT_Z = new BlockVector3(0, 0, 1);
    public static final BlockVector3 UNIT_MINUS_X = new BlockVector3(-1, 0, 0);
    public static final BlockVector3 UNIT_MINUS_Y = new BlockVector3(0, -1, 0);
    public static final BlockVector3 UNIT_MINUS_Z = new BlockVector3(0, 0, -1);
    public static final BlockVector3 ONE = new BlockVector3(1, 1, 1);

    public static BlockVector3 at(int x, int y, int z) {
        if (y == 0 && x == 0 && z == 0) return ZERO;
        if (y == 1 && x == 1 && z == 1) return ONE;
        return new BlockVector3(x, y, z);
    }

    public static BlockVector3 at(double x, double y, double z) {
        return at((int) Math.floor(x), (int) Math.floor(y), (int) Math.floor(z));
    }

    // Same wire format and inclusive limits as math::BlockVector3::packed.
    public static boolean isLongPackable(BlockVector3 v) {
        return -30_000_000 <= v.x && v.x <= 30_000_000
            && -30_000_000 <= v.z && v.z <= 30_000_000
            && -2048 <= v.y && v.y <= 2047;
    }

    public static void checkLongPackable(BlockVector3 v) {
        if (!isLongPackable(v)) throw new IllegalArgumentException("Location exceeds long packing limits: " + v);
    }

    public long toLongPackedForm() {
        checkLongPackable(this);
        long mask = BitMath.mask(26);
        return (x & mask) | ((z & mask) << 26) | ((long) y << 52);
    }

    public static BlockVector3 fromLongPackedForm(long word) {
        return at(BitMath.unpackX(word), BitMath.unpackY(word), BitMath.unpackZ(word));
    }

    private static final class Order {
        static final Comparator<BlockVector3> YZX =
            Comparator.comparingInt(BlockVector3::y).thenComparingInt(BlockVector3::z).thenComparingInt(BlockVector3::x);
    }

    public static Comparator<BlockVector3> sortByCoordsYzx() { return Order.YZX; }

    @Deprecated(forRemoval = true) public int getX() { return x; }
    @Deprecated(forRemoval = true) public int getY() { return y; }
    @Deprecated(forRemoval = true) public int getZ() { return z; }
    @Deprecated(forRemoval = true) public int getBlockX() { return x; }
    @Deprecated(forRemoval = true) public int getBlockY() { return y; }
    @Deprecated(forRemoval = true) public int getBlockZ() { return z; }
    public BlockVector3 withX(int value) { return at(value, y, z); }
    public BlockVector3 withY(int value) { return at(x, value, z); }
    public BlockVector3 withZ(int value) { return at(x, y, value); }

    public BlockVector3 add(int a, int b, int c) { return at(x + a, y + b, z + c); }
    public BlockVector3 add(BlockVector3 v) { return add(v.x, v.y, v.z); }
    public BlockVector3 add(BlockVector3... others) {
        int a = x, b = y, c = z;
        for (var v : others) {
            a += v.x;
            b += v.y;
            c += v.z;
        }
        return at(a, b, c);
    }

    public BlockVector3 subtract(int a, int b, int c) { return at(x - a, y - b, z - c); }
    public BlockVector3 subtract(BlockVector3 v) { return subtract(v.x, v.y, v.z); }
    public BlockVector3 subtract(BlockVector3... others) {
        int a = x, b = y, c = z;
        for (var v : others) {
            a -= v.x;
            b -= v.y;
            c -= v.z;
        }
        return at(a, b, c);
    }

    public BlockVector3 multiply(int a, int b, int c) { return at(x * a, y * b, z * c); }
    public BlockVector3 multiply(int n) { return multiply(n, n, n); }
    public BlockVector3 multiply(BlockVector3 v) { return multiply(v.x, v.y, v.z); }
    public BlockVector3 multiply(BlockVector3... others) {
        int a = x, b = y, c = z;
        for (var v : others) {
            a *= v.x;
            b *= v.y;
            c *= v.z;
        }
        return at(a, b, c);
    }

    public BlockVector3 divide(int a, int b, int c) { return at(x / a, y / b, z / c); }
    public BlockVector3 divide(BlockVector3 v) { return divide(v.x, v.y, v.z); }
    public BlockVector3 divide(int n) { return divide(n, n, n); }
    public BlockVector3 shr(int a, int b, int c) { return at(x >> a, y >> b, z >> c); }
    public BlockVector3 shr(int n) { return shr(n, n, n); }
    public BlockVector3 shl(int a, int b, int c) { return at(x << a, y << b, z << c); }
    public BlockVector3 shl(int n) { return shl(n, n, n); }
    public int lengthSq() { return x * x + y * y + z * z; }
    public double length() { return Math.sqrt(lengthSq()); }
    public int distanceSq(BlockVector3 v) {
        int dx = v.x - x, dy = v.y - y, dz = v.z - z;
        return dx * dx + dy * dy + dz * dz;
    }

    public double distance(BlockVector3 v) { return Math.sqrt(distanceSq(v)); }
    public BlockVector3 normalize() {
        double length = length();
        return at(x / length, y / length, z / length);
    }

    public double dot(BlockVector3 v) { return x * v.x + y * v.y + z * v.z; }
    public BlockVector3 cross(BlockVector3 v) {
        return new BlockVector3(y * v.z - z * v.y, z * v.x - x * v.z, x * v.y - y * v.x);
    }

    public boolean containedWithin(BlockVector3 min, BlockVector3 max) {
        return min.x <= x && x <= max.x && min.y <= y && y <= max.y && min.z <= z && z <= max.z;
    }

    public BlockVector3 clampY(int min, int max) {
        if (min > max) throw new IllegalArgumentException("minimum cannot be greater than maximum");
        if (y < min) return withY(min);
        if (y > max) return withY(max);
        return this;
    }

    public BlockVector3 floor() { return this; }
    public BlockVector3 ceil() { return this; }
    public BlockVector3 round() { return this; }
    public BlockVector3 abs() { return at(Math.abs(x), Math.abs(y), Math.abs(z)); }

    public BlockVector3 transform2D(double degrees, double cx, double cz, double tx, double tz) {
        return toVector3().transform2D(degrees, cx, cz, tx, tz).toBlockPoint();
    }

    public double toPitch() {
        // Negate y as an int before widening, including Integer.MIN_VALUE.
        if (x == 0 && z == 0) return y > 0 ? -90 : 90;
        return Math.toDegrees(Math.atan(-y / Math.sqrt((double) x * x + (double) z * z)));
    }

    public double toYaw() { return toVector3().toYaw(); }

    public BlockVector3 getMinimum(BlockVector3 v) {
        return new BlockVector3(Math.min(x, v.x), Math.min(y, v.y), Math.min(z, v.z));
    }

    public BlockVector3 getMaximum(BlockVector3 v) {
        return new BlockVector3(Math.max(x, v.x), Math.max(y, v.y), Math.max(z, v.z));
    }

    public BlockVector2 toBlockVector2() { return BlockVector2.at(x, z); }
    public Vector3 toVector3() { return Vector3.at(x, y, z); }
    @Override public String toString() { return "(" + x + ", " + y + ", " + z + ")"; }
    public String toParserString() { return x + "," + y + "," + z; }
}
