// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.chunk;

import com.google.common.base.Preconditions;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockTypes;
import com.sk89q.worldedit.world.storage.InvalidFormatException;
import net.minecraft.nbt.CompoundTag;

/** Resolve registered Java identities once per palette, then bind the Rust-decoded indices. */
final class SectionPalette {
    private SectionPalette() {}

    private static <V> BlockState with(BlockState state, Property<V> property, String value) {
        return state.with(property, property.getValueFor(value));
    }

    static BlockState state(String id, CompoundTag properties) throws InvalidFormatException {
        var type = BlockTypes.get(id);
        if (type == null) throw new InvalidFormatException("Invalid block type: " + id);
        BlockState state = type.getDefaultState();
        if (properties == null) return state;
        for (var property : state.getStates().keySet()) {
            var text = properties.getString(property.name()).orElse(null);
            if (text != null) {
                try {
                    state = with(state, property, text);
                } catch (IllegalArgumentException failure) {
                    throw new InvalidFormatException("Invalid block state for " + state.getBlockType().id()
                        + ", " + property.name() + ": " + text);
                }
            }
        }
        return state;
    }

    static void padded(BlockState[] palette, long[] data, BlockState[] output) throws InvalidFormatException {
        int[] indices = new PackedIntArrayReader(data).decode(output.length);
        assign(palette, indices, indices.length, output);
        if (output.length > indices.length) Preconditions.checkElementIndex(indices.length, indices.length);
    }

    static void assign(BlockState[] palette, int[] indices, int count, BlockState[] output)
            throws InvalidFormatException {
        for (int i = 0; i < count; i++) {
            int index = indices[i];
            if (index >= palette.length) throw new InvalidFormatException("Invalid block state table entry: " + index);
            output[i] = palette[index];
        }
    }
}
