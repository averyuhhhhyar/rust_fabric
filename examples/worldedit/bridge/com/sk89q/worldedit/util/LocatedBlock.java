// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BaseBlock;
import java.util.Objects;

public record LocatedBlock(BlockVector3 location, BaseBlock block) {
    public LocatedBlock {
        Objects.requireNonNull(location);
        Objects.requireNonNull(block);
    }

    @Deprecated(forRemoval = true) public BlockVector3 getLocation() { return location; }
    @Deprecated(forRemoval = true) public BaseBlock getBlock() { return block; }
}
