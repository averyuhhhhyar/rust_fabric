// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.chunk;

import com.sk89q.jnbt.CompoundTag;
import com.sk89q.worldedit.world.DataException;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.storage.InvalidFormatException;
import org.enginehub.linbus.tree.LinCompoundTag;

public class AnvilChunk16 extends AnvilChunk13 {
    @Deprecated
    public AnvilChunk16(CompoundTag tag) throws DataException { this(tag.toLinTag()); }

    public AnvilChunk16(LinCompoundTag tag) throws DataException { super(tag); }

    @Override
    protected void readBlockStates(BlockState[] palette, long[] data, BlockState[] output)
            throws InvalidFormatException {
        SectionPalette.padded(palette, data, output);
    }
}
