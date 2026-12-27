// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.history.change;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.history.UndoContext;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.biome.BiomeType;
import java.util.Objects;

public record BiomeChange3D(BlockVector3 position, BiomeType previous, BiomeType current) implements Change {
    public BiomeChange3D {
        Objects.requireNonNull(position);
        Objects.requireNonNull(previous);
        Objects.requireNonNull(current);
    }

    @Deprecated(forRemoval = true) public BlockVector3 getPosition() { return position; }
    @Deprecated(forRemoval = true) public BiomeType getPrevious() { return previous; }
    @Deprecated(forRemoval = true) public BiomeType getCurrent() { return current; }

    @Override public void undo(UndoContext context) throws WorldEditException {
        context.getExtent().setBiome(position, previous);
    }

    @Override public void redo(UndoContext context) throws WorldEditException {
        context.getExtent().setBiome(position, current);
    }
}
