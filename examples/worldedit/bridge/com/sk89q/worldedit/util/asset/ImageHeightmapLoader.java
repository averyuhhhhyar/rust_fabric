// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.asset;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.util.asset.holder.ImageHeightmap;
import dev.rustfabric.worldedit.HeightSampler;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.util.Collections;
import java.util.LinkedHashSet;
import java.util.Set;

public class ImageHeightmapLoader extends AssetLoader<ImageHeightmap> {
    private static final Set<String> EXTENSIONS = Collections.unmodifiableSet(
        new LinkedHashSet<>(java.util.List.of("png", "jpg", "jpeg", "gif", "bmp", "wbmp", "tif", "tiff")));

    public ImageHeightmapLoader(WorldEdit worldEdit, Path assetDir) {
        super(worldEdit, assetDir);
    }

    @Override public ImageHeightmap loadAssetFromPath(Path path) throws Exception {
        Path file = localFile(path);
        if (file == null) return null;
        try (var stream = Files.newInputStream(file, LinkOption.NOFOLLOW_LINKS)) {
            var image = HeightSampler.decode(stream.readNBytes(HeightSampler.MAX_BYTES + 1));
            return image == null ? null : new ImageHeightmap(image);
        }
    }

    @Override public Set<String> getAllowedExtensions() { return EXTENSIONS; }
}
