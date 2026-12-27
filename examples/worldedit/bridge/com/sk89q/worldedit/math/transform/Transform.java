// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.math.transform;

import com.sk89q.worldedit.math.Vector3;

/** Coordinate transform, including transformations supplied by Java callers. */
public interface Transform {
    boolean isIdentity();
    Vector3 apply(Vector3 input);
    Transform inverse();
    Transform combine(Transform other);
}
