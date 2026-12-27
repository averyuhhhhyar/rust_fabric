// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world;

/** Vertical limits used by the detached region API. */
public interface World {
    int getMinY();
    int getMaxY();
}
