// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.math;

/** Immutable double coordinates for JVM callers. */
public record Vector2(double x, double z) {
    public static final Vector2 ZERO = new Vector2(0, 0);
    public static final Vector2 UNIT_X = new Vector2(1, 0);
    public static final Vector2 UNIT_Z = new Vector2(0, 1);
    public static final Vector2 ONE = new Vector2(1, 1);

    public static Vector2 at(double x, double z) {
        if (x == 0 && z == 0) return ZERO;
        if (x == 1 && z == 1) return ONE;
        return new Vector2(x, z);
    }

    @Deprecated(forRemoval = true) public double getX() { return x; }
    @Deprecated(forRemoval = true) public double getZ() { return z; }
    public int blockX() { return (int) Math.floor(x); }
    public int blockZ() { return (int) Math.floor(z); }
    public Vector2 withX(double value) { return at(value, z); }
    public Vector2 withZ(double value) { return at(x, value); }

    public Vector2 add(double a, double b) { return at(x + a, z + b); }
    public Vector2 add(Vector2 v) { return add(v.x, v.z); }
    public Vector2 add(Vector2... others) {
        double a = x, b = z;
        for (var v : others) {
            a += v.x;
            b += v.z;
        }
        return at(a, b);
    }

    public Vector2 subtract(double a, double b) { return at(x - a, z - b); }
    public Vector2 subtract(Vector2 v) { return subtract(v.x, v.z); }
    public Vector2 subtract(Vector2... others) {
        double a = x, b = z;
        for (var v : others) {
            a -= v.x;
            b -= v.z;
        }
        return at(a, b);
    }

    public Vector2 multiply(double a, double b) { return at(x * a, z * b); }
    public Vector2 multiply(double n) { return multiply(n, n); }
    public Vector2 multiply(Vector2 v) { return multiply(v.x, v.z); }
    public Vector2 multiply(Vector2... others) {
        double a = x, b = z;
        for (var v : others) {
            a *= v.x;
            b *= v.z;
        }
        return at(a, b);
    }

    public Vector2 divide(double a, double b) { return at(x / a, z / b); }
    public Vector2 divide(Vector2 v) { return divide(v.x, v.z); }
    public Vector2 divide(double n) { return divide(n, n); }
    public double lengthSq() { return x * x + z * z; }
    public double length() { return Math.sqrt(lengthSq()); }
    public double distanceSq(Vector2 v) {
        double dx = v.x - x, dz = v.z - z;
        return dx * dx + dz * dz;
    }

    public double distance(Vector2 v) { return Math.sqrt(distanceSq(v)); }
    public Vector2 normalize() { return divide(length()); }
    public double dot(Vector2 v) { return x * v.x + z * v.z; }
    public boolean containedWithin(Vector2 min, Vector2 max) {
        return min.x <= x && x <= max.x && min.z <= z && z <= max.z;
    }

    public Vector2 floor() { return at(Math.floor(x), Math.floor(z)); }
    public Vector2 ceil() { return at(Math.ceil(x), Math.ceil(z)); }
    public Vector2 round() { return at(Math.floor(x + 0.5), Math.floor(z + 0.5)); }
    public Vector2 abs() { return at(Math.abs(x), Math.abs(z)); }

    public Vector2 transform2D(double degrees, double cx, double cz, double tx, double tz) {
        double angle = Math.toRadians(degrees);
        double sin = Math.sin(angle), cos = Math.cos(angle);
        double dx = x - cx, dz = z - cz;
        return new Vector2(dx * cos - dz * sin + cx + tx, dx * sin + dz * cos + cz + tz);
    }

    public Vector2 getMinimum(Vector2 v) {
        return new Vector2(Math.min(x, v.x), Math.min(z, v.z));
    }

    public Vector2 getMaximum(Vector2 v) {
        return new Vector2(Math.max(x, v.x), Math.max(z, v.z));
    }

    public static BlockVector2 toBlockPoint(double x, double z) { return BlockVector2.at(x, z); }
    public BlockVector2 toBlockPoint() { return toBlockPoint(x, z); }
    public Vector3 toVector3() { return toVector3(0); }
    public Vector3 toVector3(double y) { return Vector3.at(x, y, z); }
    @Override public String toString() { return "(" + x + ", " + z + ")"; }
    public String toParserString() { return x + "," + z; }
}
