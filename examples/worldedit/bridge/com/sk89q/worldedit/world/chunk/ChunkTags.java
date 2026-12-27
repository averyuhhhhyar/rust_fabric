// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.chunk;

import com.google.common.collect.ImmutableMap;
import com.sk89q.worldedit.math.BlockVector3;
import dev.rustfabric.worldedit.NativeNbt;
import java.util.HashMap;
import java.util.Map;
import java.util.NoSuchElementException;
import net.minecraft.nbt.ListTag;
import org.enginehub.linbus.tree.LinCompoundTag;
import org.enginehub.linbus.tree.LinIntTag;
import org.enginehub.linbus.tree.LinListTag;
import org.enginehub.linbus.tree.LinTag;
import org.enginehub.linbus.tree.LinTagType;

/** A decoded chunk needs only its coordinates and immutable block entities. */
final class ChunkTags {
    enum Format { LEGACY, FLATTENED, MODERN }

    final int x;
    final int z;
    private final LinTag<?> entities;
    private final Format format;
    private volatile Map<BlockVector3, LinCompoundTag> index;

    ChunkTags(LinCompoundTag root, Format format) {
        this.format = format;
        x = integer(root, "xPos");
        z = integer(root, "zPos");
        // Legacy versions validate TileEntities lazily. Later versions ignore a mismatched tag.
        entities = switch (format) {
            case LEGACY -> root.value().get("TileEntities");
            case FLATTENED -> root.findListTag("TileEntities", LinTagType.compoundTag());
            case MODERN -> root.findListTag("block_entities", LinTagType.compoundTag());
        };
    }

    ListTag sections(LinCompoundTag root) {
        var list = format == Format.MODERN
            ? root.getListTag("sections", LinTagType.compoundTag())
            : root.getTag("Sections", LinTagType.listTag());
        return (ListTag) NativeNbt.unwrap(list);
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

    private static int integer(LinCompoundTag data, String key) {
        return data.getTag(key, LinTagType.intTag()).value();
    }

    private int coordinate(LinCompoundTag tag, String key) {
        if (format == Format.LEGACY) return tag.value().get(key) instanceof LinIntTag n ? n.value() : 0;
        return integer(tag, key);
    }

    private Map<BlockVector3, LinCompoundTag> collect() {
        if (entities == null) {
            if (format == Format.LEGACY) throw new NoSuchElementException("No value present");
            return Map.of();
        }
        if (!(entities instanceof LinListTag<?> list)) {
            throw new IllegalStateException("TileEntities must be a list");
        }
        var items = list.asTypeChecked(LinTagType.compoundTag()).value();
        if (items.isEmpty()) return Map.of();
        var strict = format == Format.FLATTENED
            ? ImmutableMap.<BlockVector3, LinCompoundTag>builderWithExpectedSize(items.size()) : null;
        var result = strict == null ? HashMap.<BlockVector3, LinCompoundTag>newHashMap(items.size()) : null;
        for (var tag : items) {
            var pos = BlockVector3.at(coordinate(tag, "x"), coordinate(tag, "y"), coordinate(tag, "z"));
            // Legacy chunks rebuild the compound, while modern callers observe the original tag instance.
            if (strict != null) strict.put(pos, tag);
            else result.put(pos, format == Format.LEGACY ? LinCompoundTag.of(tag.value()) : tag);
        }
        return strict == null ? result : strict.build();
    }
}
