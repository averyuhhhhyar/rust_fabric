// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.math.transform;

import com.sk89q.worldedit.math.Vector3;

public record ScaleAndTranslateTransform(Vector3 offset, Vector3 scale) implements Transform {
    @Override public boolean isIdentity() {
        return offset.equals(Vector3.ZERO) && scale.equals(Vector3.ONE);
    }

    @Override public Vector3 apply(Vector3 input) {
        return input.multiply(scale).add(offset);
    }

    @Override public Transform combine(Transform other) {
        return new CombinedTransform(this, other);
    }

    @Override public Transform inverse() { return new Reverse(); }

    private final class Reverse implements Transform {
        @Override public boolean isIdentity() { return ScaleAndTranslateTransform.this.isIdentity(); }
        @Override public Transform inverse() { return ScaleAndTranslateTransform.this; }

        @Override public Vector3 apply(Vector3 input) {
            // Subtract first. Multiplying by a reciprocal changes rounding and signed zero.
            return input.subtract(offset).divide(scale);
        }

        @Override public Transform combine(Transform other) {
            return new CombinedTransform(this, other);
        }
    }
}
