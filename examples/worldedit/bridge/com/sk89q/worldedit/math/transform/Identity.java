// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.math.transform;

import com.sk89q.worldedit.math.Vector3;

public class Identity implements Transform {
    @Override public boolean isIdentity() { return true; }
    @Override public Vector3 apply(Vector3 input) { return input; }
    @Override public Transform inverse() { return this; }

    @Override public Transform combine(Transform other) {
        return other instanceof Identity ? this : other;
    }
}
