// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.math;

import java.util.Comparator;

/** Immutable double coordinates for JVM callers. */
public record Vector3(double x, double y, double z) {
    public static final Vector3 ZERO = new Vector3(0, 0, 0);
    public static final Vector3 UNIT_X = new Vector3(1, 0, 0);
    public static final Vector3 UNIT_Y = new Vector3(0, 1, 0);
    public static final Vector3 UNIT_Z = new Vector3(0, 0, 1);
    public static final Vector3 ONE = new Vector3(1, 1, 1);

    public static Vector3 at(double x, double y, double z) {
        if (y == 0 && x == 0 && z == 0) return ZERO;
        if (y == 1 && x == 1 && z == 1) return ONE;
        return new Vector3(x, y, z);
    }

    private static final class Order {
        static final Comparator<Vector3> YZX = (left, right) -> {
            int y = Double.compare(left.y, right.y);
            if (y != 0) return y;
            int z = Double.compare(left.z, right.z);
            return z != 0 ? z : Double.compare(left.x, right.x);
        };
    }

    public static Comparator<Vector3> sortByCoordsYzx() { return Order.YZX; }

    @Deprecated(forRemoval = true) public double getX() { return x; }
    @Deprecated(forRemoval = true) public double getY() { return y; }
    @Deprecated(forRemoval = true) public double getZ() { return z; }
    public int blockX() { return (int) Math.floor(x); }
    public int blockY() { return (int) Math.floor(y); }
    public int blockZ() { return (int) Math.floor(z); }
    public Vector3 withX(double value) { return at(value, y, z); }
    public Vector3 withY(double value) { return at(x, value, z); }
    public Vector3 withZ(double value) { return at(x, y, value); }

    public Vector3 add(double a, double b, double c) { return at(x + a, y + b, z + c); }
    public Vector3 add(Vector3 v) { return add(v.x, v.y, v.z); }
    public Vector3 add(Vector3... others) {
        double a = x, b = y, c = z;
        for (var v : others) {
            a += v.x;
            b += v.y;
            c += v.z;
        }
        return at(a, b, c);
    }

    public Vector3 subtract(double a, double b, double c) { return at(x - a, y - b, z - c); }
    public Vector3 subtract(Vector3 v) { return subtract(v.x, v.y, v.z); }
    public Vector3 subtract(Vector3... others) {
        double a = x, b = y, c = z;
        for (var v : others) {
            a -= v.x;
            b -= v.y;
            c -= v.z;
        }
        return at(a, b, c);
    }

    public Vector3 multiply(double a, double b, double c) { return at(x * a, y * b, z * c); }
    public Vector3 multiply(double n) { return multiply(n, n, n); }
    public Vector3 multiply(Vector3 v) { return multiply(v.x, v.y, v.z); }
    public Vector3 multiply(Vector3... others) {
        double a = x, b = y, c = z;
        for (var v : others) {
            a *= v.x;
            b *= v.y;
            c *= v.z;
        }
        return at(a, b, c);
    }

    public Vector3 divide(double a, double b, double c) { return at(x / a, y / b, z / c); }
    public Vector3 divide(Vector3 v) { return divide(v.x, v.y, v.z); }
    public Vector3 divide(double n) { return divide(n, n, n); }
    public double lengthSq() { return x * x + y * y + z * z; }
    public double length() { return Math.sqrt(lengthSq()); }
    public double distanceSq(Vector3 v) {
        double dx = v.x - x, dy = v.y - y, dz = v.z - z;
        return dx * dx + dy * dy + dz * dz;
    }

    public double distance(Vector3 v) { return Math.sqrt(distanceSq(v)); }
    public Vector3 normalize() { return divide(length()); }
    public double dot(Vector3 v) { return x * v.x + y * v.y + z * v.z; }
    public Vector3 cross(Vector3 v) {
        return new Vector3(y * v.z - z * v.y, z * v.x - x * v.z, x * v.y - y * v.x);
    }

    public boolean containedWithin(Vector3 min, Vector3 max) {
        return min.x <= x && x <= max.x && min.y <= y && y <= max.y && min.z <= z && z <= max.z;
    }

    public Vector3 clampY(int min, int max) {
        if (min > max) throw new IllegalArgumentException("minimum cannot be greater than maximum");
        if (y < min) return withY(min);
        if (y > max) return withY(max);
        return this;
    }

    public Vector3 floor() { return at(Math.floor(x), Math.floor(y), Math.floor(z)); }
    public Vector3 ceil() { return at(Math.ceil(x), Math.ceil(y), Math.ceil(z)); }
    public Vector3 round() { return at(Math.floor(x + 0.5), Math.floor(y + 0.5), Math.floor(z + 0.5)); }
    public Vector3 abs() { return at(Math.abs(x), Math.abs(y), Math.abs(z)); }

    public Vector3 transform2D(double degrees, double cx, double cz, double tx, double tz) {
        double angle = Math.toRadians(degrees);
        double sin = Math.sin(angle), cos = Math.cos(angle);
        double dx = x - cx, dz = z - cz;
        return new Vector3(dx * cos - dz * sin + cx + tx, y, dx * sin + dz * cos + cz + tz);
    }

    public double toPitch() {
        if (x == 0 && z == 0) return y > 0 ? -90 : 90;
        return Math.toDegrees(Math.atan(-y / Math.sqrt(x * x + z * z)));
    }

    public double toYaw() {
        double turn = 2 * Math.PI;
        return Math.toDegrees((Math.atan2(-x, z) + turn) % turn);
    }

    public Vector3 getMinimum(Vector3 v) {
        return new Vector3(Math.min(x, v.x), Math.min(y, v.y), Math.min(z, v.z));
    }

    public Vector3 getMaximum(Vector3 v) {
        return new Vector3(Math.max(x, v.x), Math.max(y, v.y), Math.max(z, v.z));
    }

    public static BlockVector3 toBlockPoint(double x, double y, double z) { return BlockVector3.at(x, y, z); }
    public BlockVector3 toBlockPoint() { return toBlockPoint(x, y, z); }
    public Vector2 toVector2() { return Vector2.at(x, z); }
    @Override public String toString() { return "(" + x + ", " + y + ", " + z + ")"; }
    public String toParserString() { return x + "," + y + "," + z; }
}
