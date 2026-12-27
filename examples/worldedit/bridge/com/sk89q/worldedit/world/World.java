// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world;

import com.sk89q.worldedit.extent.Extent;

/** Detached spatial bounds, including the vertical limits used by regions. */
public interface World extends Extent {
    int getMinY();
    int getMaxY();
    boolean isValid();
}
