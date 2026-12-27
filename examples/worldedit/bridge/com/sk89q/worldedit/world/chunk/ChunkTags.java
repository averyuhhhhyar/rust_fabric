// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.chunk;

import com.google.common.collect.ImmutableMap;
import com.sk89q.worldedit.math.BlockVector3;
import dev.rustfabric.worldedit.NativeNbt;
import java.util.HashMap;
import java.util.Map;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.nbt.IntTag;
import org.enginehub.linbus.tree.LinCompoundTag;

/** Keep tags lazy. Each disk version has its own duplicate and missing-key rules. */
final class ChunkTags {
    enum Format { LEGACY, FLATTENED, MODERN }

    final int x;
    final int z;
    private final CompoundTag root;
    private final Format format;
    private volatile Map<BlockVector3, LinCompoundTag> index;

    ChunkTags(CompoundTag root, Format format) {
        this.root = root;
        this.format = format;
        x = integer(root, "xPos");
        z = integer(root, "zPos");
    }

    LinCompoundTag at(BlockVector3 pos) {
        var entries = index;
        if (entries == null) {
            synchronized (this) {
                if (index == null) index = collect();
                entries = index;
            }
        }
        return entries.get(pos);
    }

    private static int integer(CompoundTag data, String key) {
        if (data.get(key) instanceof IntTag n) return n.intValue();
        throw new IllegalArgumentException("Missing integer tag: " + key);
    }

    private int coordinate(CompoundTag tag, String key) {
        if (format == Format.LEGACY) return tag.get(key) instanceof IntTag n ? n.intValue() : 0;
        return integer(tag, key);
    }

    private Map<BlockVector3, LinCompoundTag> collect() {
        var list = root.getList(format == Format.MODERN ? "block_entities" : "TileEntities");
        if (format != Format.LEGACY && list.isEmpty()) return Map.of();
        var strict = format == Format.FLATTENED ? ImmutableMap.<BlockVector3, LinCompoundTag>builder() : null;
        var result = new HashMap<BlockVector3, LinCompoundTag>();
        for (var element : list.orElseThrow()) {
            if (!(element instanceof CompoundTag tag)) throw new IllegalArgumentException("Expected block entity");
            var pos = BlockVector3.at(coordinate(tag, "x"), coordinate(tag, "y"), coordinate(tag, "z"));
            var value = NativeNbt.fromMinecraft(format == Format.LEGACY ? tag.copy() : tag);
            if (strict != null) strict.put(pos, value);
            else result.put(pos, value);
        }
        return strict == null ? result : strict.build();
    }
}
