// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.history.change;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.history.UndoContext;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import java.util.Objects;

public record BlockChange(BlockVector3 position, BaseBlock previous, BaseBlock current) implements Change {
    public BlockChange {
        Objects.requireNonNull(position);
        Objects.requireNonNull(previous);
        Objects.requireNonNull(current);
    }

    public <P extends BlockStateHolder<P>, C extends BlockStateHolder<C>> BlockChange(BlockVector3 p, P old, C next) {
        this(p, old.toBaseBlock(), next.toBaseBlock());
    }

    @Deprecated(forRemoval = true) public BlockVector3 getPosition() { return position; }
    @Deprecated(forRemoval = true) public BaseBlock getPrevious() { return previous; }
    @Deprecated(forRemoval = true) public BaseBlock getCurrent() { return current; }

    @Override public void undo(UndoContext context) throws WorldEditException {
        context.getExtent().setBlock(position, previous);
    }

    @Override public void redo(UndoContext context) throws WorldEditException {
        context.getExtent().setBlock(position, current);
    }
}
