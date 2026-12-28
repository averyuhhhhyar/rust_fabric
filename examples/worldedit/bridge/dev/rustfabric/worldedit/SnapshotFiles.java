// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import com.sk89q.worldedit.world.snapshot.experimental.SnapshotInfo;
import com.sk89q.worldedit.world.snapshot.experimental.fs.FileSystemSnapshotDatabase;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.time.Instant;
import java.time.ZoneId;
import java.time.ZonedDateTime;
import java.util.zip.GZIPInputStream;
import org.enginehub.linbus.tree.LinRootEntry;

/** Validate an immutable local backup path before opening a capability or JVM stream. */
public final class SnapshotFiles {
    private SnapshotFiles() {}

    public static Path local(Path root) throws IOException {
        return LocalPaths.local(root, "Snapshot");
    }

    public static byte[] encode(String path) {
        if (path.length() > 65536 || !StandardCharsets.UTF_8.newEncoder().canEncode(path)) {
            throw new IllegalArgumentException("Invalid snapshot path");
        }
        return path.getBytes(StandardCharsets.UTF_8);
    }

    /** Read a single big-endian record from the database index or live command session. */
    public static SnapshotInfo readInfo(ByteBuffer data) throws IOException {
        if (data.remaining() < 17) throw new IOException("Incomplete snapshot record");
        int size = data.getInt();
        if (size < 1 || size > data.remaining() - 13) throw new IOException("Invalid snapshot identifier");
        String id = new String(data.array(), data.arrayOffset() + data.position(), size, StandardCharsets.UTF_8);
        data.position(data.position() + size);
        ZoneId zone = ZoneId.systemDefault();
        ZonedDateTime time = switch (data.get()) {
            case 0 -> ZonedDateTime.of(data.getChar(), data.getChar(), data.getChar(),
                data.getChar(), data.getChar(), data.getChar(), 0, zone);
            case 1 -> Instant.ofEpochSecond(data.getLong(), data.getInt()).atZone(zone);
            default -> throw new IOException("Unknown snapshot timestamp format");
        };
        return SnapshotInfo.create(FileSystemSnapshotDatabase.createUri(id), time);
    }

    public static LinRootEntry readLegacy(InputStream stream) throws IOException {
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
            return NativeNbt.readRoot(input);
        }
    }
}
