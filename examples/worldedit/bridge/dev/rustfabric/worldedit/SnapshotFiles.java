// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.FileSystems;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.NoSuchFileException;
import java.nio.file.Path;
import java.nio.file.attribute.BasicFileAttributes;
import java.util.zip.GZIPInputStream;
import org.enginehub.linbus.tree.LinRootEntry;

/** Validate an immutable local backup path before opening a capability or JVM stream. */
public final class SnapshotFiles {
    private SnapshotFiles() {}

    public static Path local(Path root) throws IOException {
        if (root.getFileSystem() != FileSystems.getDefault()) {
            throw new IllegalArgumentException("Expected a local snapshot path");
        }
        Path path = root.toAbsolutePath().normalize();
        if (!Path.of(path.toString()).equals(path)) {
            throw new IllegalArgumentException("Snapshot root must be representable as text");
        }
        Path current = path.getRoot();
        for (Path part : path) {
            current = current.resolve(part);
            try {
                if (Files.readAttributes(current, BasicFileAttributes.class, LinkOption.NOFOLLOW_LINKS).isSymbolicLink()) {
                    throw new IllegalArgumentException("Snapshot root cannot contain symbolic links");
                }
            } catch (NoSuchFileException missing) {
                break;
            }
        }
        return path;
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
