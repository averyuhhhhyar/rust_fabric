// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.chunk;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.DataException;
import com.sk89q.worldedit.world.block.BaseBlock;
import dev.rustfabric.worldedit.NativeNbt;
import net.minecraft.nbt.ByteTag;
import net.minecraft.nbt.CompoundTag;
import org.enginehub.linbus.tree.LinCompoundTag;

public class AnvilChunk implements Chunk {
    private static final int[] EMPTY = new int[4096];
    private static final byte[] ZERO_ADD = new byte[2048];
    private final ChunkTags tags;
    private final int[][] sections = new int[16][];

    @Deprecated
    public AnvilChunk(com.sk89q.jnbt.CompoundTag tag) throws DataException { this(tag.toLinTag()); }

    public AnvilChunk(LinCompoundTag input) throws DataException {
        var tag = NativeNbt.toMinecraft(input);
        tags = new ChunkTags(tag, ChunkTags.Format.LEGACY);
        byte[][] blocks = new byte[16][];
        byte[][] data = new byte[16][];
        byte[][] add = new byte[16][];
        for (var section : tag.getList("Sections").orElseThrow()) {
            if (!(section instanceof CompoundTag values)) continue;
            if (!(values.get("Y") instanceof ByteTag level)
                    || level.byteValue() < 0 || level.byteValue() >= sections.length) continue;
            int y = level.byteValue();
            blocks[y] = values.getByteArray("Blocks").orElseThrow();
            data[y] = values.getByteArray("Data").orElseThrow();
            values.getByteArray("Add").ifPresent(high -> add[y] = high);
        }
        // Validate the last entry for each section, in the same order as WorldEdit.
        for (byte[] row : blocks) if (row != null) LegacyBlocks.check(4096, row, false);
        for (byte[] row : data) if (row != null) LegacyBlocks.check(4096, row, true);
        for (int y = 0; y < sections.length; y++) {
            sections[y] = blocks[y] == null ? EMPTY
                : LegacyBlocks.decode(blocks[y], data[y], add[y] == null ? ZERO_ADD : add[y]);
        }
    }

    @Override
    public BaseBlock getBlock(BlockVector3 position) throws DataException {
        int y = position.y() >> 4;
        int x = position.x() - tags.x * 16;
        int z = position.z() - tags.z * 16;
        int index = x + (z * 16) + ((position.y() & 15) << 8);
        if (y < 0 || y >= sections.length || index < 0 || index >= 4096) {
            throw new DataException("Chunk does not contain position " + position);
        }
        return LegacyBlocks.block(sections[y], index, tags, position);
    }
}
