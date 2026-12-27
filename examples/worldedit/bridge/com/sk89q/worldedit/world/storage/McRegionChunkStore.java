// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.storage;

import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.world.DataException;
import com.sk89q.worldedit.world.World;
import dev.rustfabric.worldedit.NativeNbt;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import org.enginehub.linbus.tree.LinCompoundTag;

/** Compatibility entry point for Java providers of region streams. */
public abstract class McRegionChunkStore extends ChunkStore {
    public static String getFilename(BlockVector2 position) {
        return "r." + (position.x() >> 5) + "." + (position.z() >> 5) + ".mca";
    }

    protected McRegionReader getReader(BlockVector2 pos, String worldName) throws DataException, IOException {
        var stream = getInputStream(getFilename(pos), worldName);
        try {
            return new McRegionReader(stream);
        } catch (IOException | RuntimeException | Error failure) {
            // Readers own the supplied stream only after the region header passed.
            try (stream) {
                throw failure;
            }
        }
    }

    @Override
    public LinCompoundTag getChunkData(BlockVector2 position, World world) throws DataException, IOException {
        try (var reader = getReader(position, world.getName());
             var input = new DataInputStream(reader.getChunkInputStream(position))) {
            return NativeNbt.readRoot(input).value();
        }
    }

    protected abstract InputStream getInputStream(String name, String worldName) throws IOException, DataException;
}
