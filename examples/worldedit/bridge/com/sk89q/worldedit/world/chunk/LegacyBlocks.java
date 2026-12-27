// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.chunk;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.DataException;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockTypes;
import com.sk89q.worldedit.world.registry.LegacyMapper;
import com.sk89q.worldedit.world.storage.InvalidFormatException;
import dev.rustfabric.worldedit.EarlierSections;

/** Resolve legacy IDs through the active registry. Rust decodes the bytes in bulk. */
final class LegacyBlocks {
    private LegacyBlocks() {}

    static void check(int size, byte[] bytes, boolean data) throws InvalidFormatException {
        if (bytes.length != (data ? size / 2 : size)) {
            String field = data ? "block data" : "blocks";
            throw new InvalidFormatException("Chunk " + field + " byte array expected to be "
                + size + " bytes; found " + bytes.length);
        }
    }

    static int[] decode(byte[] blocks, byte[] data, byte[] add) throws InvalidFormatException {
        int[] values = new int[blocks.length];
        if (!EarlierSections.nibbles(blocks, data, add, values)) {
            throw new InvalidFormatException("Invalid legacy chunk array lengths");
        }
        return values;
    }

    static BaseBlock block(int[] values, int index, ChunkTags tags, BlockVector3 pos) throws DataException {
        int entry = values[index];
        if (entry == Integer.MIN_VALUE) throw new DataException("Chunk does not contain position " + pos);
        int id = entry >> 4;
        int data = entry & 15;
        var state = LegacyMapper.getInstance().getBlockFromLegacy(id, data);
        if (state == null) {
            System.getLogger(WorldEdit.class.getName()).log(System.Logger.Level.WARNING,
                "Unknown legacy block " + id + ":" + data + " found when loading legacy anvil chunk.");
            return BlockTypes.AIR.getDefaultState().toBaseBlock();
        }
        return state.toBaseBlock(tags.at(pos));
    }
}
