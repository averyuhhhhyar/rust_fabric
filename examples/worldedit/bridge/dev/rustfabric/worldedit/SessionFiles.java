// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import java.io.IOException;
import java.io.Writer;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.NoSuchFileException;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.nio.file.StandardOpenOption;
import java.nio.file.attribute.BasicFileAttributes;
import java.util.Objects;
import java.util.UUID;

/** Shared publication rules for direct and automatic UUID session saves.
 * The owner must keep the local directory and its ancestors stable. */
public final class SessionFiles {
    private static final Object COMMIT = new Object();
    private static final int MAX_PROFILE_BYTES = 1024 * 1024;

    @FunctionalInterface public interface Write {
        void accept(Writer output) throws IOException;
    }

    private SessionFiles() {}

    public static Path file(Path root, UUID id) throws IOException {
        return LocalPaths.local(root, "Session").resolve(Objects.requireNonNull(id) + ".json");
    }

    public static BasicFileAttributes regular(Path file) throws IOException {
        var info = Files.readAttributes(file, BasicFileAttributes.class, LinkOption.NOFOLLOW_LINKS);
        if (!info.isRegularFile()) throw new IOException("Expected a regular session file");
        return info;
    }

    public static void removeNull(Path root, UUID id, BasicFileAttributes observed) throws IOException {
        Path file = file(root, id);
        synchronized (COMMIT) {
            if (observed.fileKey() != null && observed.fileKey().equals(regular(file).fileKey())) {
                Files.deleteIfExists(file);
            }
        }
    }

    // Automatic updates need a bounded copy to check for intervening edits.
    static String read(Path file) throws IOException {
        try {
            regular(file);
            try (var input = Files.newInputStream(file, LinkOption.NOFOLLOW_LINKS)) {
                byte[] bytes = input.readNBytes(MAX_PROFILE_BYTES + 1);
                if (bytes.length > MAX_PROFILE_BYTES) throw new IOException("Oversized session file");
                return StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(bytes)).toString();
            }
        } catch (NoSuchFileException missing) {
            return null;
        }
    }

    public static void replace(Path root, UUID id, Write write) throws IOException {
        replace(file(root, id), write, null, false);
    }

    static void update(Path target, String previous, String next) throws IOException {
        if (!StandardCharsets.UTF_8.newEncoder().canEncode(next)
                || next.getBytes(StandardCharsets.UTF_8).length > MAX_PROFILE_BYTES) {
            throw new IOException("Invalid or oversized session update");
        }
        replace(target, out -> out.write(next), previous, true);
    }

    private static void replace(Path target, Write write, String previous, boolean check) throws IOException {
        Path scratch = target.resolveSibling(target.getFileName() + "." + UUID.randomUUID() + ".tmp");
        var output = Files.newBufferedWriter(scratch, StandardCharsets.UTF_8,
            StandardOpenOption.CREATE_NEW, StandardOpenOption.WRITE, LinkOption.NOFOLLOW_LINKS);
        try {
            try (output) {
                write.accept(output);
            }
            synchronized (COMMIT) {
                LocalPaths.local(target.getParent(), "Session");
                if (check && !Objects.equals(previous, read(target))) {
                    throw new IOException("Session changed outside the current session manager");
                }
                if (Files.exists(target, LinkOption.NOFOLLOW_LINKS)) regular(target);
                Files.move(scratch, target, StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
            }
        } catch (IOException | RuntimeException | Error failure) {
            try {
                Files.deleteIfExists(scratch);
            } catch (IOException cleanup) {
                failure.addSuppressed(cleanup);
            }
            throw failure;
        }
    }
}
