// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.session.storage;

import com.google.gson.Gson;
import com.google.gson.JsonParseException;
import com.sk89q.worldedit.LocalSession;
import dev.rustfabric.worldedit.LocalPaths;
import java.io.File;
import java.io.IOException;
import java.io.InputStreamReader;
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

/** UUID session files under a caller-owned, stable local directory. */
public class JsonFileSessionStore implements SessionStore {
    private static final Gson JSON = new Gson();
    // Coordinate deleting an observed null record with commit by another
    // instance. Neither serialization nor file reads hold this monitor.
    private static final Object COMMIT = new Object();
    private final Path directory;

    @Deprecated public JsonFileSessionStore(File dir) { this(dir.toPath()); }

    public JsonFileSessionStore(Path dir) {
        directory = Objects.requireNonNull(dir).toAbsolutePath().normalize();
        try {
            Files.createDirectories(LocalPaths.local(directory, "Session"));
        } catch (IOException failure) {
            System.getLogger(JsonFileSessionStore.class.getName()).log(
                System.Logger.Level.WARNING, "Cannot create session directory", failure);
        }
    }

    private Path path(UUID id) throws IOException {
        // Player names, script names and other session properties never enter the path.
        return LocalPaths.local(directory, "Session").resolve(Objects.requireNonNull(id) + ".json");
    }

    private static BasicFileAttributes regular(Path file) throws IOException {
        var info = Files.readAttributes(file, BasicFileAttributes.class, LinkOption.NOFOLLOW_LINKS);
        if (!info.isRegularFile()) throw new IOException("Expected a regular session file");
        return info;
    }

    @Override public LocalSession load(UUID id) throws IOException {
        Path file = path(id);
        try {
            var observed = regular(file);
            try (var input = Files.newInputStream(file, LinkOption.NOFOLLOW_LINKS);
                 var reader = new InputStreamReader(input, StandardCharsets.UTF_8.newDecoder())) {
                var session = JSON.fromJson(reader, LocalSession.class);
                if (session != null) return session;
            }
            // Do not unlink a new save that superseded the null record.
            synchronized (COMMIT) {
                if (observed.fileKey() != null && observed.fileKey().equals(regular(file).fileKey())) {
                    Files.deleteIfExists(file);
                }
            }
            return new LocalSession();
        } catch (NoSuchFileException missing) {
            return new LocalSession();
        } catch (JsonParseException malformed) {
            throw new IOException(malformed);
        }
    }

    @Override public void save(UUID id, LocalSession session) throws IOException {
        Objects.requireNonNull(session);
        Path target = path(id);
        Path scratch = directory.resolve(id + "." + UUID.randomUUID() + ".tmp");
        var output = Files.newBufferedWriter(scratch, StandardCharsets.UTF_8,
            StandardOpenOption.CREATE_NEW, StandardOpenOption.WRITE, LinkOption.NOFOLLOW_LINKS);
        try {
            try (output) {
                // A live subclass can contain bindings, server references and other
                // implementation details. Only LocalSession owns saved properties.
                JSON.toJson(session, LocalSession.class, output);
            }
            synchronized (COMMIT) {
                if (Files.exists(target, LinkOption.NOFOLLOW_LINKS)) regular(target);
                Files.move(scratch, target, StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
            }
        } catch (IOException | RuntimeException | Error failure) {
            try {
                Files.deleteIfExists(scratch);
            } catch (IOException cleanup) {
                failure.addSuppressed(cleanup);
            }
            if (failure instanceof JsonParseException) throw new IOException(failure);
            throw failure;
        }
    }
}
