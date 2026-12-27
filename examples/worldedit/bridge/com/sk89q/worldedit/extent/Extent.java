// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent;

import com.sk89q.worldedit.math.BlockVector3;

/** Spatial bounds and block reads for a WorldEdit coordinate system. */
public interface Extent extends InputExtent {
    BlockVector3 getMinimumPoint();
    BlockVector3 getMaximumPoint();
}
