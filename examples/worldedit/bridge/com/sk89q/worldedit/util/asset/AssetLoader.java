// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.asset;

import com.google.common.cache.Cache;
import com.google.common.cache.CacheBuilder;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.util.io.file.FilenameException;
import dev.rustfabric.worldedit.LocalPaths;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.time.Duration;
import java.util.Objects;
import java.util.Set;

/** Resolve a confined file and cache successful loads only. */
public abstract class AssetLoader<T> {
    private final WorldEdit worldEdit;
    private final Path root;
    private final Cache<String, T> cache = CacheBuilder.newBuilder()
        .maximumSize(8).expireAfterAccess(Duration.ofMinutes(5)).build();

    public AssetLoader(WorldEdit worldEdit, Path assetDir) {
        this.worldEdit = Objects.requireNonNull(worldEdit);
        root = assetDir.toAbsolutePath().normalize();
    }

    static Path localFile(Path root, Path file) throws IOException {
        var path = file.toAbsolutePath().normalize();
        if (!path.startsWith(root)) return null;
        LocalPaths.local(path, "Asset");
        if (!Files.isRegularFile(path, LinkOption.NOFOLLOW_LINKS)) return null;
        return path;
    }

    final Path localFile(Path path) throws IOException {
        return localFile(root, path);
    }

    final void clearCache() { cache.invalidateAll(); }

    public T getAsset(String path) {
        T previous = cache.getIfPresent(path);
        if (previous != null) return previous;
        String[] extensions = getAllowedExtensions().toArray(String[]::new);
        if (extensions.length == 0 || path.isEmpty() || path.equals("#")) return null;
        try {
            if (!Files.isDirectory(LocalPaths.local(root, "Assets"), LinkOption.NOFOLLOW_LINKS)) return null;
            Path file = worldEdit.getSafeOpenFile(null, root.toFile(), path, extensions[0], extensions).toPath();
            if (localFile(file) == null) return null;
            T asset = loadAssetFromPath(file);
            if (asset != null) cache.put(path, asset);
            return asset;
        } catch (FilenameException | IllegalArgumentException ignored) {
            return null;
        } catch (Exception failure) {
            WorldEdit.logger.warn("Could not load a WorldEdit asset", failure);
            return null;
        }
    }

    protected abstract T loadAssetFromPath(Path path) throws Exception;
    public abstract Set<String> getAllowedExtensions();
}
