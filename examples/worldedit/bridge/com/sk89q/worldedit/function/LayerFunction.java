// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.math.BlockVector3;

public interface LayerFunction {
    boolean isGround(BlockVector3 point);
    boolean apply(BlockVector3 point, int depth) throws WorldEditException;
}
