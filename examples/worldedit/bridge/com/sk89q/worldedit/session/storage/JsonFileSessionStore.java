// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.session.storage;

import com.google.gson.Gson;
import com.google.gson.JsonParseException;
import com.sk89q.worldedit.LocalSession;
import dev.rustfabric.worldedit.LocalPaths;
import dev.rustfabric.worldedit.SessionFiles;
import java.io.File;
import java.io.IOException;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.NoSuchFileException;
import java.nio.file.Path;
import java.util.Objects;
import java.util.UUID;

/** UUID session files under a caller-owned, stable local directory. */
public class JsonFileSessionStore implements SessionStore {
    private static final Gson JSON = new Gson();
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

    @Override public LocalSession load(UUID id) throws IOException {
        Path file = SessionFiles.file(directory, id);
        try {
            var observed = SessionFiles.regular(file);
            try (var input = Files.newInputStream(file, LinkOption.NOFOLLOW_LINKS);
                 var reader = new InputStreamReader(input, StandardCharsets.UTF_8.newDecoder())) {
                var session = JSON.fromJson(reader, LocalSession.class);
                if (session != null) return session;
            }
            SessionFiles.removeNull(directory, id, observed);
            return new LocalSession();
        } catch (NoSuchFileException missing) {
            return new LocalSession();
        } catch (JsonParseException malformed) {
            throw new IOException(malformed);
        }
    }

    @Override public void save(UUID id, LocalSession session) throws IOException {
        Objects.requireNonNull(session);
        try {
            // Exclude subclass-only bindings and server references from user files.
            SessionFiles.replace(directory, id, output -> JSON.toJson(session, LocalSession.class, output));
        } catch (JsonParseException failure) {
            throw new IOException(failure);
        }
    }
}
