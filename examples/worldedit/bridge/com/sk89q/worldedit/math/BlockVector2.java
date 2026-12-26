// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.math;

import java.util.Comparator;

/** JVM block coordinates retain Java int overflow and floor semantics. */
public record BlockVector2(int x, int z) {
    public static final BlockVector2 ZERO = new BlockVector2(0, 0);
    public static final BlockVector2 UNIT_X = new BlockVector2(1, 0);
    public static final BlockVector2 UNIT_Z = new BlockVector2(0, 1);
    public static final BlockVector2 ONE = new BlockVector2(1, 1);

    public static BlockVector2 at(int x, int z) {
        if (x == 0 && z == 0) return ZERO;
        if (x == 1 && z == 1) return ONE;
        return new BlockVector2(x, z);
    }

    public static BlockVector2 at(double x, double z) {
        return at((int) Math.floor(x), (int) Math.floor(z));
    }

    public static final Comparator<BlockVector2> COMPARING_GRID_ARRANGEMENT =
        Comparator.comparingInt(BlockVector2::z).thenComparingInt(BlockVector2::x);

    @Deprecated(forRemoval = true) public int getX() { return x; }
    @Deprecated(forRemoval = true) public int getZ() { return z; }
    @Deprecated(forRemoval = true) public int getBlockX() { return x; }
    @Deprecated(forRemoval = true) public int getBlockZ() { return z; }
    public BlockVector2 withX(int value) { return at(value, z); }
    public BlockVector2 withZ(int value) { return at(x, value); }

    public BlockVector2 add(int a, int b) { return at(x + a, z + b); }
    public BlockVector2 add(BlockVector2 v) { return add(v.x, v.z); }
    public BlockVector2 add(BlockVector2... others) {
        int a = x, b = z;
        for (var v : others) {
            a += v.x;
            b += v.z;
        }
        return at(a, b);
    }

    public BlockVector2 subtract(int a, int b) { return at(x - a, z - b); }
    public BlockVector2 subtract(BlockVector2 v) { return subtract(v.x, v.z); }
    public BlockVector2 subtract(BlockVector2... others) {
        int a = x, b = z;
        for (var v : others) {
            a -= v.x;
            b -= v.z;
        }
        return at(a, b);
    }

    public BlockVector2 multiply(int a, int b) { return at(x * a, z * b); }
    public BlockVector2 multiply(int n) { return multiply(n, n); }
    public BlockVector2 multiply(BlockVector2 v) { return multiply(v.x, v.z); }
    public BlockVector2 multiply(BlockVector2... others) {
        int a = x, b = z;
        for (var v : others) {
            a *= v.x;
            b *= v.z;
        }
        return at(a, b);
    }

    public BlockVector2 divide(int a, int b) { return at(x / a, z / b); }
    public BlockVector2 divide(BlockVector2 v) { return divide(v.x, v.z); }
    public BlockVector2 divide(int n) { return divide(n, n); }
    public BlockVector2 shr(int a, int b) { return at(x >> a, z >> b); }
    public BlockVector2 shr(int n) { return shr(n, n); }
    public int lengthSq() { return x * x + z * z; }
    public double length() { return Math.sqrt(lengthSq()); }
    public int distanceSq(BlockVector2 v) {
        int dx = v.x - x, dz = v.z - z;
        return dx * dx + dz * dz;
    }

    public double distance(BlockVector2 v) { return Math.sqrt(distanceSq(v)); }
    public BlockVector2 normalize() {
        double length = length();
        return at(x / length, z / length);
    }

    public int dot(BlockVector2 v) { return x * v.x + z * v.z; }
    public boolean containedWithin(BlockVector2 min, BlockVector2 max) {
        return min.x <= x && x <= max.x && min.z <= z && z <= max.z;
    }

    public BlockVector2 floor() { return this; }
    public BlockVector2 ceil() { return this; }
    public BlockVector2 round() { return this; }
    public BlockVector2 abs() { return at(Math.abs(x), Math.abs(z)); }

    public BlockVector2 transform2D(double degrees, double cx, double cz, double tx, double tz) {
        return toVector2().transform2D(degrees, cx, cz, tx, tz).toBlockPoint();
    }

    public BlockVector2 getMinimum(BlockVector2 v) {
        return new BlockVector2(Math.min(x, v.x), Math.min(z, v.z));
    }

    public BlockVector2 getMaximum(BlockVector2 v) {
        return new BlockVector2(Math.max(x, v.x), Math.max(z, v.z));
    }

    public Vector2 toVector2() { return Vector2.at(x, z); }
    public BlockVector3 toBlockVector3() { return toBlockVector3(0); }
    public BlockVector3 toBlockVector3(int y) { return BlockVector3.at(x, y, z); }
    public Vector3 toVector3() { return toVector3(0); }
    public Vector3 toVector3(double y) { return Vector3.at(x, y, z); }
    @Override public String toString() { return "(" + x + ", " + z + ")"; }
    public String toParserString() { return x + "," + z; }
}
