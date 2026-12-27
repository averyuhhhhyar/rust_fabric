// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Path;
import java.util.zip.GZIPInputStream;
import org.enginehub.linbus.tree.LinRootEntry;

/** Validate an immutable local backup path before opening a capability or JVM stream. */
public final class SnapshotFiles {
    private SnapshotFiles() {}

    public static Path local(Path root) throws IOException {
        return LocalPaths.local(root, "Snapshot");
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
