// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.history.change;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.history.UndoContext;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.world.biome.BiomeType;

/** @deprecated This adapter always edits Y=0. Use {@link BiomeChange3D} for a full position. */
@Deprecated
public class BiomeChange implements Change {
    private final BlockVector2 position;
    private final BiomeChange3D change;

    public BiomeChange(BlockVector2 position, BiomeType previous, BiomeType current) {
        this.position = position;
        change = new BiomeChange3D(position.toBlockVector3(), previous, current);
    }

    public BlockVector2 getPosition() { return position; }
    public BiomeType getPrevious() { return change.previous(); }
    public BiomeType getCurrent() { return change.current(); }

    @Override public void undo(UndoContext context) throws WorldEditException { change.undo(context); }
    @Override public void redo(UndoContext context) throws WorldEditException { change.redo(context); }
}
