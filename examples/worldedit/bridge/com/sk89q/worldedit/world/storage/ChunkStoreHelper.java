// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.storage;

import com.sk89q.jnbt.CompoundTag;
import com.sk89q.jnbt.NBTInputStream;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.internal.Constants;
import com.sk89q.worldedit.world.DataException;
import com.sk89q.worldedit.world.DataFixer;
import com.sk89q.worldedit.world.chunk.AnvilChunk;
import com.sk89q.worldedit.world.chunk.AnvilChunk13;
import com.sk89q.worldedit.world.chunk.AnvilChunk16;
import com.sk89q.worldedit.world.chunk.AnvilChunk18;
import com.sk89q.worldedit.world.chunk.Chunk;
import com.sk89q.worldedit.world.chunk.OldChunk;
import java.io.IOException;
import java.io.InputStream;
import org.enginehub.linbus.tree.LinCompoundTag;
import org.enginehub.linbus.tree.LinNumberTag;

public class ChunkStoreHelper {
    private ChunkStoreHelper() {}

    @FunctionalInterface
    public interface ChunkDataInputSupplier {
        InputStream openInputStream() throws DataException, IOException;
    }

    @Deprecated
    public static CompoundTag readCompoundTag(ChunkDataInputSupplier supplier) throws DataException, IOException {
        try (var nbt = new NBTInputStream(supplier.openInputStream())) {
            var tag = nbt.readNamedTag().getTag();
            if (tag instanceof CompoundTag root) return root;
            throw new ChunkStoreException("CompoundTag expected for chunk; got " + tag.getClass().getName());
        }
    }

    @Deprecated
    public static Chunk getChunk(CompoundTag tag) throws DataException { return getChunk(tag.toLinTag()); }

    public static Chunk getChunk(LinCompoundTag tag) throws DataException {
        // Inspect the immutable compatibility view to avoid copying a chunk just to choose its reader.
        int version = tag.value().get("DataVersion") instanceof LinNumberTag<?> number
            ? number.value().intValue() : -1;
        var platform = WorldEdit.getInstance().getPlatformManager().queryCapability(Capability.WORLD_EDITING);
        int current = platform.getDataVersion();
        // Pre-Anvil chunks have neither an explicit version nor sections.
        if ((version > 0 || hasSections(tag)) && version < current) {
            var fixer = platform.getDataFixer();
            if (fixer != null) {
                tag = fixer.fixUp(DataFixer.FixTypes.CHUNK, tag, version);
                version = current;
            }
        }
        if (version >= Constants.DATA_VERSION_MC_1_18) return new AnvilChunk18(tag);
        if (!(tag.value().get("Level") instanceof LinCompoundTag level)) {
            throw new ChunkStoreException("Missing root 'Level' tag");
        }
        if (version >= Constants.DATA_VERSION_MC_1_16) return new AnvilChunk16(level);
        if (version >= Constants.DATA_VERSION_MC_1_13) return new AnvilChunk13(level);
        return level.value().containsKey("Sections") ? new AnvilChunk(level) : new OldChunk(level);
    }

    private static boolean hasSections(LinCompoundTag root) {
        return root.value().get("Level") instanceof LinCompoundTag level && level.value().containsKey("Sections");
    }
}
