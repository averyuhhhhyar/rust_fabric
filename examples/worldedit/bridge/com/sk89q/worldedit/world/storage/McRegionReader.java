// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.storage;

import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.util.io.ForwardSeekableInputStream;
import com.sk89q.worldedit.world.DataException;
import java.io.ByteArrayInputStream;
import java.io.Closeable;
import java.io.DataInputStream;
import java.io.EOFException;
import java.io.IOException;
import java.io.InputStream;
import java.util.zip.GZIPInputStream;
import java.util.zip.InflaterInputStream;

/** Stream adapter for Java callers. Native snapshots read their own region files. */
public class McRegionReader implements Closeable {
    protected static final int VERSION_GZIP = 1;
    protected static final int VERSION_DEFLATE = 2;
    protected static final int SECTOR_BYTES = 4096;
    protected static final int SECTOR_INTS = SECTOR_BYTES / Integer.BYTES;
    public static final int CHUNK_HEADER_SIZE = 5;

    protected ForwardSeekableInputStream stream;
    protected DataInputStream dataStream;
    protected int[] offsets;

    public McRegionReader(InputStream input) throws IOException {
        stream = new ForwardSeekableInputStream(input);
        dataStream = new DataInputStream(stream);
        offsets = new int[SECTOR_INTS];
        for (int i = 0; i < offsets.length; i++) offsets[i] = dataStream.readInt();
    }

    public boolean hasChunk(int x, int z) { return offsets[x + z * 32] != 0; }

    public synchronized InputStream getChunkInputStream(BlockVector2 position) throws IOException, DataException {
        int x = position.x() & 31;
        int z = position.z() & 31;
        int offset = offsets[x + z * 32];
        if (offset == 0) throw new DataException("The chunk at " + position + " is not generated");

        stream.seek((long) (offset >> 8) * SECTOR_BYTES);
        int length = dataStream.readInt();
        if (length > (offset & 255) * SECTOR_BYTES) {
            throw new DataException("MCRegion chunk at " + x + "," + z + " has an invalid length of " + length);
        }
        byte version = dataStream.readByte();
        // Reject even Integer.MIN_VALUE before subtracting, avoiding a wrapped 2 GiB allocation.
        if (length == Integer.MIN_VALUE) throw new DataException("MCRegion chunk length overflows");
        byte[] payload = new byte[length - 1];
        try {
            dataStream.readFully(payload);
        } catch (EOFException incomplete) {
            throw new DataException("MCRegion file does not contain " + x + "," + z + " in full");
        }
        var source = new ByteArrayInputStream(payload);
        return switch (version) {
            case VERSION_GZIP -> new GZIPInputStream(source);
            case VERSION_DEFLATE -> new InflaterInputStream(source);
            default -> throw new DataException("MCRegion chunk at " + x + "," + z
                + " has an unsupported version of " + version);
        };
    }

    @Override
    public void close() throws IOException { stream.close(); }
}
