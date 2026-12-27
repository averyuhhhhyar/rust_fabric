// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.math.transform;

import com.sk89q.worldedit.math.Vector3;
import java.util.Arrays;
import java.util.Collection;
import java.util.Objects;

/** Invoke caller-owned transforms in order on their original JVM thread. */
public class CombinedTransform implements Transform {
    private final Transform[] transforms;

    public CombinedTransform(Transform... transforms) {
        this.transforms = transforms.clone();
    }

    public CombinedTransform(Collection<Transform> transforms) {
        this(transforms.toArray(new Transform[transforms.size()]));
    }

    @Override public boolean isIdentity() {
        for (var op : transforms) if (!op.isIdentity()) return false;
        return true;
    }

    @Override public Vector3 apply(Vector3 vector) {
        for (var op : transforms) vector = op.apply(vector);
        return vector;
    }

    @Override public Transform inverse() {
        var reverse = new Transform[transforms.length];
        for (int i = 0; i < reverse.length; ++i) {
            reverse[i] = transforms[reverse.length - 1 - i].inverse();
        }
        return new CombinedTransform(reverse);
    }

    @Override public Transform combine(Transform other) {
        Objects.requireNonNull(other);
        if (!(other instanceof CombinedTransform chain)) return new CombinedTransform(this, other);
        int size = chain.transforms.length;
        Transform[] merged = Arrays.copyOf(transforms, transforms.length + size, Transform[].class);
        System.arraycopy(chain.transforms, 0, merged, transforms.length, size);
        return new CombinedTransform(merged);
    }
}
