// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.storage;

import com.sk89q.worldedit.world.DataException;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.util.zip.ZipException;
import java.util.zip.ZipFile;

public class ZippedLegacyChunkStore extends LegacyChunkStore {
    private final ZipFile zip;
    private String folder;

    public ZippedLegacyChunkStore(File file, String folder) throws IOException, ZipException {
        zip = ChunkZip.open(file);
        this.folder = folder;
    }

    public ZippedLegacyChunkStore(File file) throws IOException, ZipException {
        this(file, null);
    }

    private synchronized String resolve(String file) {
        if (folder != null) return ChunkZip.prefix(folder, file);
        if (zip.getEntry("level.dat") != null) return file;
        if (ChunkZip.find(zip, "world/level.dat") != null) return "world/" + file;
        var entries = zip.entries();
        while (entries.hasMoreElements()) {
            String name = entries.nextElement().getName();
            if (name.endsWith("/level.dat") || name.endsWith("\\level.dat")) {
                folder = name.substring(0, name.length() - "/level.dat".length());
                // On the first custom-folder lookup WorldEdit omits the separator.
                // Subsequent lookups use the stored folder and the normal separator.
                return folder + file;
            }
        }
        return file;
    }

    @Override
    protected InputStream getInputStream(String first, String second, String name) throws IOException, DataException {
        return ChunkZip.read(zip, resolve(first + "/" + second + "/" + name), false);
    }

    @Override
    public void close() throws IOException {
        zip.close();
    }

    @Override
    public boolean isValid() {
        return true;
    }
}
