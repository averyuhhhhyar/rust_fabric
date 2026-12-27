// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.chunk;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.DataException;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockTypes;
import com.sk89q.worldedit.world.storage.InvalidFormatException;
import dev.rustfabric.worldedit.NativeNbt;
import java.util.HashMap;
import java.util.Map;
import java.util.NoSuchElementException;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.nbt.ListTag;
import net.minecraft.nbt.NumericTag;
import net.minecraft.nbt.StringTag;
import net.minecraft.nbt.Tag;
import org.enginehub.linbus.tree.LinCompoundTag;

/** Materialize section state references while preserving the public subclass hook. */
public class AnvilChunk18 implements Chunk {
    private final ChunkTags tags;
    private final Map<Integer, BlockState[]> sections = new HashMap<>();

    @Deprecated
    public AnvilChunk18(com.sk89q.jnbt.CompoundTag tag) throws DataException { this(tag.toLinTag()); }

    @SuppressWarnings("this-escape")
    public AnvilChunk18(LinCompoundTag input) throws DataException {
        var tag = NativeNbt.toMinecraft(input);
        tags = new ChunkTags(tag, ChunkTags.Format.MODERN);
        for (var element : tag.getList("sections").orElseThrow()) {
            if (!(element instanceof CompoundTag section)) throw new InvalidFormatException("Expected section compound");
            var level = section.get("Y");
            if (!(level instanceof NumericTag y)) {
                throw new InvalidFormatException("Y is not numeric: "
                    + (level == null ? "null" : level.asString().orElseGet(level::toString)));
            }
            int sectionY = y.box().intValue();
            var states = section.getCompound("block_states").orElse(null);
            if (states == null) continue;
            if (!(states.get("palette") instanceof ListTag entries)) {
                throw new InvalidFormatException("Invalid block palette in section " + sectionY + ": expected a list");
            }
            var palette = new BlockState[entries.size()];
            if (palette.length == 0) continue;
            for (int index = 0; index < palette.length; index++) {
                try {
                    palette[index] = state(entries.get(index));
                } catch (InvalidFormatException | IllegalArgumentException | IllegalStateException
                        | NoSuchElementException problem) {
                    throw new InvalidFormatException("Invalid block palette entry in section " + sectionY
                        + " at index " + index + ": " + problem.getMessage());
                }
            }
            if (palette.length == 1) {
                sections.put(sectionY, palette);
            } else {
                long[] data = states.getLongArray("data").orElseThrow();
                var blocks = new BlockState[4096];
                sections.put(sectionY, blocks);
                readBlockStates(palette, data, blocks);
            }
        }
    }

    private static BlockState state(Tag entry) throws InvalidFormatException {
        if (entry instanceof CompoundTag wrapper && wrapper.size() == 1
                && wrapper.contains("")) entry = wrapper.get("");
        if (entry instanceof StringTag name) return SectionPalette.state(name.asString().orElseThrow(), null);
        if (!(entry instanceof CompoundTag tag)) {
            throw new InvalidFormatException("Expected a block ID string or a block state compound, got " + entry.getType().getName());
        }
        var id = tag.getString("id").or(() -> tag.getString("Name")).orElseThrow();
        var properties = tag.getCompound("properties").or(() -> tag.getCompound("Properties"));
        return SectionPalette.state(id, properties.orElse(null));
    }

    protected void readBlockStates(BlockState[] palette, long[] data, BlockState[] output)
            throws InvalidFormatException {
        SectionPalette.padded(palette, data, output);
    }

    @Override
    public BaseBlock getBlock(BlockVector3 position) throws DataException {
        var blocks = sections.get(position.y() >> 4);
        if (blocks == null) return BlockTypes.AIR.getDefaultState().toBaseBlock();
        int x = position.x() - tags.x * 16;
        int z = position.z() - tags.z * 16;
        var state = blocks[blocks.length == 1 ? 0 : ((position.y() & 15) << 8) | (z << 4) | x];
        var entity = tags.at(position);
        return entity == null ? state.toBaseBlock() : state.toBaseBlock(entity);
    }
}
