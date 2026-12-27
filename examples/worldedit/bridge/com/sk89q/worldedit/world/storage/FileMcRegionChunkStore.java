// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.storage;

import com.sk89q.worldedit.world.DataException;
import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;

public class FileMcRegionChunkStore extends McRegionChunkStore {
    private final File root;

    public FileMcRegionChunkStore(File path) {
        root = path;
    }

    @Override
    protected InputStream getInputStream(String name, String world) throws IOException, DataException {
        var folder = ChunkFiles.directory(ChunkFiles.root(root), "region");
        String selected = null;
        // Preserve the provider's entry order when both old and new extensions exist.
        try (var files = Files.newDirectoryStream(folder)) {
            for (var file : files) {
                String entry = file.getFileName().toString();
                if (!entry.endsWith(".mca") && !entry.endsWith(".mcr")) continue;
                if (name.equalsIgnoreCase(entry.substring(0, entry.length() - 1) + "a")) {
                    selected = entry;
                    break;
                }
            }
        }
        if (selected == null) throw new MissingChunkException();
        try {
            return ChunkFiles.open(folder, selected);
        } catch (FileNotFoundException missing) {
            throw new MissingChunkException();
        }
    }

    @Override
    public boolean isValid() {
        try {
            var path = ChunkFiles.root(root);
            try {
                ChunkFiles.directory(path, "region");
            } catch (FileNotFoundException missing) {
                ChunkFiles.directory(ChunkFiles.directory(path, "DIM-1"), "region");
            }
            return true;
        } catch (FileNotFoundException missing) {
            return false;
        }
    }
}
