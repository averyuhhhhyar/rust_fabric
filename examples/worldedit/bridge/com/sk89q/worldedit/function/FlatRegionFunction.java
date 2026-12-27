// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.math.BlockVector2;

@FunctionalInterface
public interface FlatRegionFunction {
    boolean apply(BlockVector2 position) throws WorldEditException;
}
