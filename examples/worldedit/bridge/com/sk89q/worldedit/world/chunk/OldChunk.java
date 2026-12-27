// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.chunk;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.DataException;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockTypes;
import dev.rustfabric.worldedit.NativeNbt;
import org.enginehub.linbus.tree.LinCompoundTag;

public class OldChunk implements Chunk {
    private final ChunkTags tags;
    private final int[] values;

    @Deprecated
    public OldChunk(com.sk89q.jnbt.CompoundTag tag) throws DataException { this(tag.toLinTag()); }

    public OldChunk(LinCompoundTag input) throws DataException {
        var tag = NativeNbt.toMinecraft(input);
        byte[] blocks = tag.getByteArray("Blocks").orElseThrow();
        byte[] data = tag.getByteArray("Data").orElseThrow();
        tags = new ChunkTags(tag, ChunkTags.Format.LEGACY);
        LegacyBlocks.check(32768, blocks, false);
        LegacyBlocks.check(32768, data, true);
        values = LegacyBlocks.decode(blocks, data, new byte[0]);
    }

    @Override
    public BaseBlock getBlock(BlockVector3 position) throws DataException {
        if (position.y() >= 128) return BlockTypes.VOID_AIR.getDefaultState().toBaseBlock();
        int x = position.x() - tags.x * 16;
        int z = position.z() - tags.z * 16;
        int index = position.y() + (z + x * 16) * 128;
        if (index < 0 || index >= values.length) throw new DataException("Chunk does not contain position " + position);
        return LegacyBlocks.block(values, index, tags, position);
    }
}
