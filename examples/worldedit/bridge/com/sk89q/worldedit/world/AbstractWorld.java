// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import java.nio.file.Path;

public abstract class AbstractWorld implements World {
    public final <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 position, B block)
            throws WorldEditException {
        return setBlock(position, block, SideEffectSet.defaults());
    }

    public BlockVector3 getMinimumPoint() { return BlockVector3.at(-30_000_000, getMinY(), -30_000_000); }
    public BlockVector3 getMaximumPoint() { return BlockVector3.at(30_000_000, getMaxY(), 30_000_000); }
    public Path getStoragePath() { return null; }
    public Operation commit() { return null; }
}
