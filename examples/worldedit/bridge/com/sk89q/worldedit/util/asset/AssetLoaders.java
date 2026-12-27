// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.asset;

import com.google.common.io.MoreFiles;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.util.asset.holder.ImageHeightmap;
import com.sk89q.worldedit.util.io.file.FilenameException;
import dev.rustfabric.worldedit.LocalPaths;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;

/** Select the first registered loader for each asset type and suffix. */
public class AssetLoaders {
    private final WorldEdit worldEdit;
    private final List<AssetLoader<?>> loaders = new ArrayList<>();
    private final Map<Class<?>, Map<String, AssetLoader<?>>> formats = new HashMap<>();
    private Path directory;
    private long generation;

    public AssetLoaders(WorldEdit worldEdit) {
        this.worldEdit = worldEdit;
    }

    public void init() {
        long active;
        synchronized (this) { active = ++generation; }
        try {
            var root = LocalPaths.local(worldEdit.getWorkingDirectoryPath("assets"), "Assets");
            // A configuration provider may unload inside getWorkingDirectoryPath.
            synchronized (this) { if (active != generation) return; }
            Files.createDirectories(root);
            var images = new ImageHeightmapLoader(worldEdit, root);
            synchronized (this) {
                if (active != generation) return;
                directory = root;
                registerAssetLoader(images, ImageHeightmap.class);
            }
        } catch (IOException | IllegalArgumentException invalid) {
            WorldEdit.logger.warn("Cannot initialize the WorldEdit asset directory", invalid);
        }
    }

    public synchronized void uninit() {
        generation++;
        directory = null;
        loaders.forEach(AssetLoader::clearCache);
        formats.clear();
        // The public registration history survives uninit in WorldEdit.
    }

    public <T> void registerAssetLoader(AssetLoader<T> loader, Class<T> assetClass) {
        var suffixes = List.copyOf(loader.getAllowedExtensions());
        synchronized (this) {
            loaders.add(loader);
            var entries = formats.computeIfAbsent(assetClass, ignored -> new LinkedHashMap<>());
            for (var suffix : suffixes) entries.putIfAbsent(suffix, loader);
        }
    }

    // registerAssetLoader binds each row to one Java class token.
    @SuppressWarnings("unchecked")
    private synchronized <T> Map<String, AssetLoader<T>> snapshot(Class<T> type) {
        var entries = formats.get(type);
        if (entries == null) return Map.of();
        return (Map<String, AssetLoader<T>>) (Map<?, ?>) new LinkedHashMap<>(entries);
    }

    private static boolean present(Path root, Path path) {
        try {
            return AssetLoader.localFile(root, path) != null;
        } catch (IOException | IllegalArgumentException invalid) {
            return false;
        }
    }

    public <T> Optional<AssetLoader<T>> getAssetLoader(Class<T> assetClass, String filename) {
        Path root;
        Map<String, AssetLoader<T>> entries;
        synchronized (this) {
            root = directory;
            entries = snapshot(assetClass);
        }
        if (root == null || entries.isEmpty()) return Optional.empty();
        try {
            var suffixes = entries.keySet().toArray(String[]::new);
            var ext = MoreFiles.getFileExtension(Path.of(filename));
            var preferred = entries.containsKey(ext) ? ext : suffixes[0];
            var file = worldEdit.getSafeOpenFile(null, root.toFile(), filename, preferred, suffixes).toPath();
            if (present(root, file)) return Optional.ofNullable(entries.get(MoreFiles.getFileExtension(file)));
        } catch (FilenameException | IllegalArgumentException invalid) {
            return Optional.empty();
        }
        return Optional.empty();
    }

    public <T> List<AssetLoader<T>> getAssetLoaders(Class<T> assetClass) {
        return List.copyOf(snapshot(assetClass).values());
    }

    public List<Path> getFilesForAsset(Class<?> assetClass) {
        Path root;
        java.util.Set<String> suffixes;
        synchronized (this) {
            root = directory;
            suffixes = snapshot(assetClass).keySet();
        }
        if (root == null || suffixes.isEmpty()) return List.of();
        try (var files = Files.newDirectoryStream(LocalPaths.local(root, "Assets"))) {
            var found = new ArrayList<Path>();
            for (var path : files) {
                if (suffixes.contains(MoreFiles.getFileExtension(path)) && present(root, path)) found.add(path);
            }
            return List.copyOf(found);
        } catch (IOException | IllegalArgumentException unavailable) {
            return List.of();
        }
    }

    public synchronized List<AssetLoader<?>> getAssetLoaders() { return List.copyOf(loaders); }
}
