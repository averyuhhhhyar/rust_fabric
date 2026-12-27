// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BlockState;

/** Resolve a state in this extent without retaining a live game object. */
public interface InputExtent {
    BlockState getBlock(BlockVector3 position);
}
