// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.chunk;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.DataException;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockTypes;
import com.sk89q.worldedit.world.storage.InvalidFormatException;
import dev.rustfabric.worldedit.EarlierSections;
import dev.rustfabric.worldedit.NativeNbt;
import net.minecraft.nbt.ByteTag;
import net.minecraft.nbt.CompoundTag;
import org.enginehub.linbus.tree.LinCompoundTag;

public class AnvilChunk13 implements Chunk {
    private final ChunkTags tags;
    private final BlockState[][] sections = new BlockState[16][];

    @Deprecated
    public AnvilChunk13(com.sk89q.jnbt.CompoundTag tag) throws DataException { this(tag.toLinTag()); }

    @SuppressWarnings("this-escape")
    public AnvilChunk13(LinCompoundTag input) throws DataException {
        var tag = NativeNbt.toMinecraft(input);
        tags = new ChunkTags(tag, ChunkTags.Format.FLATTENED);
        for (var section : tag.getList("Sections").orElseThrow()) {
            if (!(section instanceof CompoundTag data)) continue;
            if (!(data.get("Y") instanceof ByteTag level)
                    || level.byteValue() < 0 || level.byteValue() >= sections.length) continue;
            var states = data.getList("Palette").orElseThrow();
            if (states.isEmpty()) continue;
            var palette = new BlockState[states.size()];
            for (int i = 0; i < palette.length; i++) {
                var entry = states.getCompound(i).orElseThrow();
                palette[i] = SectionPalette.state(entry.getString("Name").orElseThrow(),
                    entry.getCompound("Properties").orElse(null));
            }
            var blocks = new BlockState[4096];
            sections[level.byteValue()] = blocks;
            readBlockStates(palette, data.getLongArray("BlockStates").orElseThrow(), blocks);
        }
    }

    protected void readBlockStates(BlockState[] palette, long[] data, BlockState[] output)
            throws InvalidFormatException {
        int[] indices = new int[output.length];
        int count = EarlierSections.contiguous(data, palette.length, indices);
        if (count < 0) throw new InvalidFormatException("Invalid palette size");
        SectionPalette.assign(palette, indices, count, output);
        if (count < output.length) throw new InvalidFormatException("Too short block state table");
    }

    @Override
    public BaseBlock getBlock(BlockVector3 position) throws DataException {
        int y = position.y() >> 4;
        if (y < 0 || y >= sections.length) throw new DataException("Chunk does not contain position " + position);
        int x = position.x() - tags.x * 16;
        int z = position.z() - tags.z * 16;
        var state = sections[y] == null ? BlockTypes.AIR.getDefaultState()
            : sections[y][((position.y() & 15) << 8) | (z << 4) | x];
        return state.toBaseBlock(tags.at(position));
    }
}
