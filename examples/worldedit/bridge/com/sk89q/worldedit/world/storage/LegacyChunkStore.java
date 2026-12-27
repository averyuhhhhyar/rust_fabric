// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.storage;

import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.world.DataException;
import com.sk89q.worldedit.world.World;
import dev.rustfabric.worldedit.NativeNbt;
import dev.rustfabric.worldedit.SnapshotStorage;
import java.io.DataInputStream;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.zip.GZIPInputStream;
import org.enginehub.linbus.tree.LinCompoundTag;

public abstract class LegacyChunkStore extends ChunkStore {
    private static String path(BlockVector2 position) {
        byte[] bytes = new byte[32];
        int end = SnapshotStorage.legacy(position.x(), position.z(), bytes);
        if (end < 0 || end > bytes.length) throw new IllegalStateException("Invalid legacy chunk path");
        return new String(bytes, 0, end, StandardCharsets.US_ASCII);
    }

    public static String getFilename(BlockVector2 position, String separator) {
        return path(position).replace("/", String.valueOf(separator));
    }

    public static String getFilename(BlockVector2 position) {
        return getFilename(position, File.separator);
    }

    @Override
    public LinCompoundTag getChunkData(BlockVector2 position, World world) throws DataException, IOException {
        String[] parts = path(position).split("/");
        InputStream stream = getInputStream(parts[0], parts[1], parts[2]);
        GZIPInputStream gzip;
        try {
            gzip = new GZIPInputStream(stream);
        } catch (IOException | RuntimeException | Error failure) {
            // A malformed header fails before the decoder takes ownership.
            try (stream) {
                throw failure;
            }
        }
        try (var input = new DataInputStream(gzip)) {
            return NativeNbt.readRoot(input).toLinTag();
        }
    }

    protected abstract InputStream getInputStream(String first, String second, String file)
        throws IOException, DataException;
}
