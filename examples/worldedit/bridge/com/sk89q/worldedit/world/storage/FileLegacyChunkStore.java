// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.storage;

import com.sk89q.worldedit.world.DataException;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;

public class FileLegacyChunkStore extends LegacyChunkStore {
    private final File root;

    public FileLegacyChunkStore(File path) {
        root = path;
    }

    @Override
    protected InputStream getInputStream(String first, String second, String name) throws DataException {
        try {
            var folder = ChunkFiles.directory(ChunkFiles.root(root), first);
            return ChunkFiles.open(ChunkFiles.directory(folder, second), name);
        } catch (IOException absent) {
            throw new MissingChunkException();
        }
    }

    @Override
    public boolean isValid() {
        return true;
    }
}
