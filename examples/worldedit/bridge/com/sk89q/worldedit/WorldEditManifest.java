// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit;

import com.google.gson.Strictness;
import com.google.gson.stream.JsonReader;
import com.google.gson.stream.JsonToken;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.UncheckedIOException;
import java.net.URISyntaxException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.jar.JarFile;

/** Metadata from the archive defining this class, never another mod on the classpath. */
public class WorldEditManifest {
    public static final String WORLD_EDIT_VERSION = "WorldEdit-Version";
    public static final String WORLD_EDIT_KIND = "WorldEdit-Kind";

    public enum Kind {
        MOD("mods"), PLUGIN("plugins"), UNKNOWN("mods/plugins");

        public final String folderName;

        Kind(String folderName) {
            this.folderName = folderName;
        }
    }

    private final String version;
    private final Kind kind;

    private WorldEditManifest(String version, Kind kind) {
        this.version = version;
        this.kind = kind;
    }

    public String getWorldEditVersion() { return version; }
    public Kind getWorldEditKind() { return kind; }

    public static WorldEditManifest load() {
        var source = WorldEditManifest.class.getProtectionDomain().getCodeSource();
        var location = source == null ? null : source.getLocation();
        if (location != null && "file".equals(location.getProtocol())) {
            try {
                Path path = Path.of(location.toURI());
                if (Files.isRegularFile(path)) {
                    try (var jar = new JarFile(path.toFile())) {
                        var manifest = jar.getManifest();
                        if (manifest != null) {
                            var attributes = manifest.getMainAttributes();
                            String version = attributes.getValue(WORLD_EDIT_VERSION);
                            String kind = attributes.getValue(WORLD_EDIT_KIND);
                            if (version != null || kind != null) {
                                return new WorldEditManifest(version == null ? "(unknown)" : version, kind(kind));
                            }
                        }
                        String version = fabricVersion(jar);
                        if (version != null) return new WorldEditManifest(version, Kind.MOD);
                    }
                }
            } catch (URISyntaxException ex) {
                throw new IllegalArgumentException(ex);
            } catch (IOException ex) {
                throw new UncheckedIOException(ex);
            }
        }
        return new WorldEditManifest("(unknown)", Kind.UNKNOWN);
    }

    private static Kind kind(String value) {
        return switch (value) {
            case "MOD" -> Kind.MOD;
            case "PLUGIN" -> Kind.PLUGIN;
            case null, default -> Kind.UNKNOWN;
        };
    }

    // Cargo owns fabric.mod.json. Report this port's version, not its upstream target.
    private static String fabricVersion(JarFile jar) throws IOException {
        var entry = jar.getJarEntry("fabric.mod.json");
        if (entry == null) return null;
        try (var reader = new JsonReader(new InputStreamReader(jar.getInputStream(entry), StandardCharsets.UTF_8))) {
            reader.setStrictness(Strictness.STRICT);
            if (reader.peek() != JsonToken.BEGIN_OBJECT) return null;
            reader.beginObject();
            String id = null;
            String version = null;
            while (reader.hasNext()) {
                switch (reader.nextName()) {
                    case "id" -> {
                        if (id != null || reader.peek() != JsonToken.STRING) return null;
                        id = reader.nextString();
                    }
                    case "version" -> {
                        if (version != null || reader.peek() != JsonToken.STRING) return null;
                        version = reader.nextString();
                    }
                    default -> reader.skipValue();
                }
            }
            reader.endObject();
            return reader.peek() == JsonToken.END_DOCUMENT && "worldedit".equals(id)
                && version != null && !version.isBlank() ? version : null;
        }
    }
}
