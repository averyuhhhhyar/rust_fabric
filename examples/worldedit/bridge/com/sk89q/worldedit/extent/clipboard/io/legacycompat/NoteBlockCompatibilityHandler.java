// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard.io.legacycompat;

import com.sk89q.worldedit.registry.state.IntegerProperty;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockTypes;
import org.enginehub.linbus.tree.LinByteTag;

public class NoteBlockCompatibilityHandler implements NBTCompatibilityHandler {
    private static final IntegerProperty NOTE = BlockTypes.NOTE_BLOCK != null
            && BlockTypes.NOTE_BLOCK.getPropertyMap().get("note") instanceof IntegerProperty note ? note : null;

    @Override public BaseBlock updateNbt(BaseBlock block) {
        if (NOTE == null || block.getBlockType() != BlockTypes.NOTE_BLOCK) return block;
        var tag = block.getNbt();
        if (tag == null || !(tag.value().get("note") instanceof LinByteTag note)) return block;
        return block.with(NOTE, note.value().intValue());
    }
}
