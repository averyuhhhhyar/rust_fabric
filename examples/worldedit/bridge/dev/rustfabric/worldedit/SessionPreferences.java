// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.Strictness;
import com.google.gson.stream.JsonReader;
import com.google.gson.stream.JsonToken;
import com.sk89q.worldedit.LocalSession;
import java.io.IOException;
import java.io.StringReader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Set;
import java.util.UUID;

/** A detached, ordered snapshot of the seven saved WorldEdit fields.
 * Worker tasks never capture actors, sessions, callbacks or Minecraft objects. */
public final class SessionPreferences {
    // Keep the persistent schema explicit in both directions. A future
    // LocalSession field must not implicitly become a user setting.
    private static final Set<String> FIELDS = Set.of("lastScript", "defaultSelector", "useServerCUI",
        "wandItem", "wandItemDefault", "navWandItem", "navWandItemDefault");
    private static final Gson JSON = new GsonBuilder().serializeNulls().setStrictness(Strictness.STRICT).create();
    private static final System.Logger LOG = System.getLogger(SessionPreferences.class.getName());
    private final Path directory;
    private final UUID id;
    private String original;
    private JsonObject document;
    private JsonObject baseline;
    private volatile boolean retry;

    private SessionPreferences(Path directory, UUID id) {
        this.directory = directory;
        this.id = id;
    }

    // Reject ambiguous or deeply nested input instead of losing data in an
    // unrelated plugin's subtree when writing a single changed setting.
    private static JsonElement read(JsonReader in, int depth) throws IOException {
        if (depth > 64) throw new IOException("Session exceeds the maximum nesting depth");
        if (in.peek() == JsonToken.BEGIN_OBJECT) {
            var object = new JsonObject();
            in.beginObject();
            while (in.hasNext()) {
                var name = in.nextName();
                if (object.has(name)) throw new IOException("Duplicate session property");
                object.add(name, read(in, depth + 1));
            }
            in.endObject();
            return object;
        }
        if (in.peek() == JsonToken.BEGIN_ARRAY) {
            var array = new JsonArray();
            in.beginArray();
            while (in.hasNext()) array.add(read(in, depth + 1));
            in.endArray();
            return array;
        }
        return JSON.fromJson(in, JsonElement.class);
    }

    public record Loaded(SessionPreferences profile, LocalSession settings) {}

    public static Loaded open(Path directory, UUID id) {
        try {
            var profile = new SessionPreferences(directory, id);
            profile.original = SessionFiles.read(SessionFiles.file(directory, id));
            if (profile.original != null) {
                try (var reader = new JsonReader(new StringReader(profile.original))) {
                    reader.setStrictness(Strictness.STRICT);
                    profile.document = read(reader, 0).getAsJsonObject();
                    if (reader.peek() != JsonToken.END_DOCUMENT) throw new IOException("Trailing session data");
                }
            }
            var settings = profile.document == null ? null : JSON.fromJson(settings(profile.document), LocalSession.class);
            return new Loaded(profile, settings);
        } catch (IOException | RuntimeException invalid) {
            // Do not include caller data, player identifiers or JSON in logs.
            LOG.log(System.Logger.Level.WARNING, "Session file unavailable. Keeping it unchanged.");
            return null;
        }
    }

    private static JsonObject settings(JsonObject source) {
        var selected = new JsonObject();
        for (String field : FIELDS) {
            if (source.has(field)) selected.add(field, source.get(field));
        }
        return selected;
    }

    private static JsonObject snapshot(LocalSession session) {
        return settings(JSON.toJsonTree(session, LocalSession.class).getAsJsonObject());
    }

    /** Capture the effective defaults after resolving wands. Do not rewrite
     * old selectors or missing modded items just because they are unavailable. */
    public void initialized(LocalSession session) {
        baseline = snapshot(session);
    }

    public Runnable capture(LocalSession session) {
        if (!session.compareAndResetDirty() && !retry) return null;
        JsonObject next = snapshot(session);
        return () -> save(next);
    }

    private void save(JsonObject next) {
        try {
            JsonObject merged = document == null ? new JsonObject() : document.deepCopy();
            for (var field : next.entrySet()) {
                String key = field.getKey();
                JsonElement value = field.getValue();
                if (value.equals(baseline.get(key))) continue;
                if (value.isJsonNull()) merged.remove(key);
                else merged.add(key, value);
            }
            if (document == null ? merged.size() != 0 : !document.equals(merged)) {
                String text = JSON.toJson(merged);
                Path file = SessionFiles.file(directory, id);
                Files.createDirectories(file.getParent());
                SessionFiles.update(file, original, text);
                document = merged;
                original = text;
            }
            baseline = next;
            retry = false;
        } catch (IOException | RuntimeException failed) {
            if (!retry) LOG.log(System.Logger.Level.WARNING, "Session update failed. Retrying at the next flush.");
            retry = true;
        }
    }
}
