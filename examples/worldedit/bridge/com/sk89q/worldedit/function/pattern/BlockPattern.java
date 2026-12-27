// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.pattern;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import java.util.Objects;

@Deprecated
public class BlockPattern extends AbstractPattern {
    private BaseBlock block;

    public BlockPattern(BlockStateHolder<?> source) { block = source.toBaseBlock(); }

    public BaseBlock getBlock() { return block; }
    public void setBlock(BlockStateHolder<?> source) { block = Objects.requireNonNull(source).toBaseBlock(); }
    @Override public BaseBlock applyBlock(BlockVector3 point) { return block; }
}
