// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import dev.rustfabric.worldedit.ConfigurationFields;
import dev.rustfabric.worldedit.LocalPaths;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.NoSuchFileException;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.nio.file.attribute.BasicFileAttributes;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Locale;
import java.util.Objects;
import java.util.Properties;
import java.util.Set;
import java.util.stream.Collectors;

/** Explicit local properties files. Live Fabric instances use the server's Rust settings instead. */
public class PropertiesConfiguration extends LocalConfiguration {
    private static final int MAX_BYTES = 1 << 20;
    private static final System.Logger LOGGER = System.getLogger(PropertiesConfiguration.class.getName());

    protected Properties properties = new Properties();
    protected File path;

    public PropertiesConfiguration(Path path) { this.path = path.toFile(); }

    @Deprecated
    public PropertiesConfiguration(File path) { this(path.toPath()); }

    private static BasicFileAttributes inspect(Path file) throws IOException {
        try {
            var attrs = Files.readAttributes(file, BasicFileAttributes.class, LinkOption.NOFOLLOW_LINKS);
            if (!attrs.isRegularFile() || attrs.size() > MAX_BYTES) {
                throw new IOException("Expected a regular properties file of at most 1 MiB");
            }
            return attrs;
        } catch (NoSuchFileException absent) {
            return null;
        }
    }

    private void read(Path file) throws IOException {
        byte[] data;
        try (var input = Files.newInputStream(file, LinkOption.NOFOLLOW_LINKS)) {
            data = input.readNBytes(MAX_BYTES + 1);
        }
        if (data.length > MAX_BYTES) throw new IOException("Oversized configuration");
        // Properties.load may update several keys before rejecting a malformed escape.
        var incoming = new Properties();
        incoming.load(new ByteArrayInputStream(data));
        properties.putAll(incoming);
    }

    private void publish(Path file, BasicFileAttributes original) throws IOException {
        var data = new ByteArrayOutputStream();
        properties.store(data, "WorldEdit configuration");
        if (data.size() > MAX_BYTES) throw new IOException("Expanded configuration exceeds 1 MiB");
        Path parent = LocalPaths.local(file.getParent(), "Configuration");
        Files.createDirectories(parent);
        Path temp = Files.createTempFile(parent, ".worldedit-", ".tmp");
        try {
            try (var output = Files.newOutputStream(temp, LinkOption.NOFOLLOW_LINKS)) {
                data.writeTo(output);
            }
            var current = inspect(file);
            if (original == null) {
                Files.move(temp, file);
            } else {
                if (current == null || !Files.isWritable(file) || !Objects.equals(current.fileKey(), original.fileKey())
                        || !current.lastModifiedTime().equals(original.lastModifiedTime()) || current.size() != original.size()) {
                    throw new IOException("Configuration changed or read-only");
                }
                Files.move(temp, file, StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
            }
        } finally {
            Files.deleteIfExists(temp);
        }
    }

    @Override public void load() {
        try {
            Path file = LocalPaths.local(path.toPath(), "Configuration");
            var original = inspect(file);
            if (original != null) read(file);
            loadExtra();
            ConfigurationFields.apply(this, this::getString, this::getInt, this::getBool);
            disallowedBlocks = getStringSet("disallowed-blocks", getDefaultDisallowedBlocks());
            defaultChangeLimit = getInt("default-max-changed-blocks", defaultChangeLimit);
            maxChangeLimit = getInt("max-changed-blocks", maxChangeLimit);
            defaultVerticalHeight = getInt("default-vertical-height", defaultVerticalHeight);
            defaultMaxPolygonalPoints = getInt("default-max-polygon-points", defaultMaxPolygonalPoints);
            maxPolygonalPoints = getInt("max-polygon-points", maxPolygonalPoints);
            defaultMaxPolyhedronPoints = getInt("default-max-polyhedron-points", defaultMaxPolyhedronPoints);
            maxPolyhedronPoints = getInt("max-polyhedron-points", maxPolyhedronPoints);
            maxRadius = getInt("max-radius", maxRadius);
            maxBrushRadius = getInt("max-brush-radius", maxBrushRadius);
            maxSuperPickaxeSize = getInt("max-super-pickaxe-size", maxSuperPickaxeSize);
            wandItem = convertLegacyItem(getString("wand-item", wandItem)).toLowerCase(Locale.ROOT);
            superPickaxeDrop = getBool("super-pickaxe-drop-items", superPickaxeDrop);
            superPickaxeManyDrop = getBool("super-pickaxe-many-drop-items", superPickaxeManyDrop);
            navigationWand = convertLegacyItem(getString("nav-wand-item", navigationWand)).toLowerCase(Locale.ROOT);
            navigationWandMaxDistance = getInt("nav-wand-distance", navigationWandMaxDistance);
            navigationUseGlass = getBool("nav-use-glass", navigationUseGlass);
            calculationTimeout = getInt("calculation-timeout", calculationTimeout);
            maxCalculationTimeout = getInt("max-calculation-timeout", maxCalculationTimeout);
            saveDir = getString("schematic-save-dir", saveDir);
            scriptsDir = getString("craftscript-dir", scriptsDir);
            butcherDefaultRadius = getInt("butcher-default-radius", butcherDefaultRadius);
            butcherMaxRadius = getInt("butcher-max-radius", butcherMaxRadius);
            allowSymlinks = getBool("allow-symbolic-links", allowSymlinks);
            serverSideCUI = getBool("server-side-cui", serverSideCUI);
            setDefaultLocaleName(getString("default-locale", defaultLocaleName));
            LocalSession.MAX_HISTORY_SIZE = Math.max(15, getInt("history-size", 15));
            initializeSnapshotConfiguration(getString("snapshots-dir", ""), getBool("snapshots-experimental", true));
            publish(file, original);
        } catch (IOException failure) {
            LOGGER.log(System.Logger.Level.WARNING, "Could not load or save WorldEdit properties", failure);
        }
    }

    protected void loadExtra() {}

    protected String getString(String key, String def) {
        String value = properties.getProperty(key);
        if (value != null) return value;
        String fallback = def == null ? "" : def;
        properties.setProperty(key, fallback);
        return fallback;
    }

    protected boolean getBool(String key, boolean def) {
        String value = properties.getProperty(key);
        if (value != null) return value.equalsIgnoreCase("true") || value.equals("1");
        properties.setProperty(key, Boolean.toString(def));
        return def;
    }

    protected int getInt(String key, int def) {
        String value = properties.getProperty(key);
        if (value != null) {
            try {
                return Integer.parseInt(value);
            } catch (NumberFormatException ignored) {
                // Replace the malformed property with the caller's default.
            }
        }
        properties.setProperty(key, Integer.toString(def));
        return def;
    }

    protected double getDouble(String key, double def) {
        String value = properties.getProperty(key);
        if (value != null) {
            try {
                return Double.parseDouble(value);
            } catch (NumberFormatException ignored) {
                // As with integers, keep the repaired value for the next save.
            }
        }
        properties.setProperty(key, Double.toString(def));
        return def;
    }

    protected Set<Integer> getIntSet(String key, int[] def) {
        String value = properties.getProperty(key);
        var values = new HashSet<Integer>();
        if (value == null) {
            properties.setProperty(key, Arrays.stream(def).mapToObj(Integer::toString).collect(Collectors.joining(",")));
            for (int n : def) values.add(n);
        } else {
            for (String part : value.split(",")) {
                try {
                    values.add(Integer.valueOf(part.trim()));
                } catch (NumberFormatException ignored) {
                    // A malformed set member does not invalidate its neighbors.
                }
            }
        }
        return values;
    }

    protected Set<String> getStringSet(String key, String[] def) {
        String value = properties.getProperty(key);
        if (value == null) {
            properties.setProperty(key, String.join(",", def));
            return new HashSet<>(Arrays.asList(def));
        }
        var values = new HashSet<String>();
        for (String part : value.split(",")) values.add(part.trim());
        return values;
    }
}
