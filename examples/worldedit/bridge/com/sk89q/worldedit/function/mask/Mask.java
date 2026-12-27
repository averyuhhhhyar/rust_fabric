// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.math.BlockVector3;

@FunctionalInterface
public interface Mask {
    boolean test(BlockVector3 vector);

    /** A general 3D predicate has no equivalent column predicate. */
    default Mask2D toMask2D() { return null; }
}
