// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.operation;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.util.collection.BlockMap;
import com.sk89q.worldedit.world.block.BaseBlock;
import java.util.Objects;

/** Visit the caller's live map. Failed delegates leave the operation retryable. */
public class SetBlockMap implements Operation {
    private final Extent target;
    private final BlockMap<BaseBlock> blocks;

    public SetBlockMap(Extent extent, BlockMap<BaseBlock> blocks) {
        target = Objects.requireNonNull(extent);
        this.blocks = Objects.requireNonNull(blocks);
    }

    @Override public Operation resume(RunContext run) throws WorldEditException {
        for (var cell : blocks.entrySet()) target.setBlock(cell.getKey(), cell.getValue());
        return null;
    }

    @Override public void cancel() {}
}
