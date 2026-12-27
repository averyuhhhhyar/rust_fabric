// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.math.transform;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import dev.rustfabric.worldedit.AffineValues;

/** Immutable WorldEdit row-major affine transform. Rust borrows only fresh primitive arrays. */
public record AffineTransform(
    double m00, double m01, double m02, double m03,
    double m10, double m11, double m12, double m13,
    double m20, double m21, double m22, double m23
) implements Transform {
    public AffineTransform() {
        this(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0);
    }

    /** @deprecated Prefer the explicit twelve-coefficient constructor. */
    @Deprecated
    public AffineTransform(double[] values) {
        this(coefficient(values, 0), coefficient(values, 1), coefficient(values, 2), coefficient(values, 3),
            coefficient(values, 4), coefficient(values, 5), coefficient(values, 6), coefficient(values, 7),
            coefficient(values, 8), coefficient(values, 9), coefficient(values, 10), coefficient(values, 11));
    }

    private static double coefficient(double[] values, int i) {
        if (values.length == 12) return values[i];
        if (values.length != 9) throw new IllegalArgumentException("Input array must have 9 or 12 elements");
        // Preserve the pinned deprecated constructor's holes at 3, 6 and 9.
        return i > 0 && i % 3 == 0 ? 0 : values[i - i / 3];
    }

    public double[] coefficients() {
        return new double[]{m00, m01, m02, m03, m10, m11, m12, m13, m20, m21, m22, m23};
    }

    private boolean hasFlag(int flag) {
        int flags = AffineValues.flags(coefficients());
        if (flags < 0) throw new IllegalStateException("Invalid affine coefficients");
        return (flags & flag) != 0;
    }

    @Override public boolean isIdentity() { return hasFlag(1); }
    public boolean isHorizontalFlip() { return hasFlag(2); }
    public boolean isVerticalFlip() { return hasFlag(4); }

    @Override public AffineTransform inverse() {
        if (isIdentity()) return this;
        var result = coefficients();
        if (!AffineValues.invert(result)) throw new IllegalStateException("Invalid affine inverse");
        return new AffineTransform(result);
    }

    public AffineTransform concatenate(double a, double b, double c, double d,
                                      double e, double f, double g, double h,
                                      double i, double j, double k, double l) {
        return concatenate(new AffineTransform(a, b, c, d, e, f, g, h, i, j, k, l));
    }

    public AffineTransform concatenate(AffineTransform other) {
        var result = coefficients();
        if (!AffineValues.compose(result, other.coefficients())) throw new IllegalStateException("Invalid product");
        return new AffineTransform(result);
    }

    public AffineTransform preConcatenate(AffineTransform other) { return other.concatenate(this); }
    public AffineTransform combine(AffineTransform other) { return concatenate(other); }

    @Override public Transform combine(Transform other) {
        return other instanceof AffineTransform affine ? concatenate(affine) : new CombinedTransform(this, other);
    }

    public AffineTransform translate(Vector3 v) { return translate(v.x(), v.y(), v.z()); }
    public AffineTransform translate(BlockVector3 v) { return translate(v.x(), v.y(), v.z()); }
    public AffineTransform translate(double x, double y, double z) {
        return concatenate(1, 0, 0, x, 0, 1, 0, y, 0, 0, 1, z);
    }

    public AffineTransform rotateX(double angle) { return rotate(0, angle); }
    public AffineTransform rotateY(double angle) { return rotate(1, angle); }
    public AffineTransform rotateZ(double angle) { return rotate(2, angle); }
    private AffineTransform rotate(int axis, double degrees) {
        var result = coefficients();
        double radians = Math.toRadians(degrees);
        if (!AffineValues.rotate(result, axis, degrees, Math.sin(radians), Math.cos(radians))) {
            throw new IllegalStateException("Invalid affine rotation");
        }
        return new AffineTransform(result);
    }

    public AffineTransform scale(double n) { return scale(n, n, n); }
    public AffineTransform scale(Vector3 v) { return scale(v.x(), v.y(), v.z()); }
    public AffineTransform scale(double x, double y, double z) {
        return concatenate(x, 0, 0, 0, 0, y, 0, 0, 0, 0, z, 0);
    }

    @Override public Vector3 apply(Vector3 v) {
        double[] point = {v.x(), v.y(), v.z()};
        if (!AffineValues.apply(coefficients(), point)) throw new IllegalStateException("Invalid affine point");
        return Vector3.at(point[0], point[1], point[2]);
    }

    @Override public String toString() {
        return String.format("Affine[%g %g %g %g, %g %g %g %g, %g %g %g %g]}",
            m00, m01, m02, m03, m10, m11, m12, m13, m20, m21, m22, m23);
    }
}
