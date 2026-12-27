// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.storage;

import com.sk89q.worldedit.world.DataException;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.util.regex.Pattern;
import java.util.zip.ZipException;
import java.util.zip.ZipFile;

public class ZippedMcRegionChunkStore extends McRegionChunkStore {
    protected File zipFile;
    protected ZipFile zip;
    protected String folder;

    public ZippedMcRegionChunkStore(File file, String folder) throws IOException, ZipException {
        zipFile = file;
        zip = ChunkZip.open(file);
        this.folder = folder;
    }

    public ZippedMcRegionChunkStore(File file) throws IOException, ZipException {
        this(file, null);
    }

    private synchronized String resolve(String file, String world) throws MissingWorldException {
        if (folder != null) return ChunkZip.prefix(folder, file);
        var pattern = Pattern.compile(world + "[\\\\/].*");
        var entries = zip.entries();
        while (entries.hasMoreElements()) {
            String name = entries.nextElement().getName();
            if (!ChunkZip.region(name) || !pattern.matcher(name).matches()) continue;
            int end = name.lastIndexOf('/');
            if (end < 0) end = name.lastIndexOf('\\');
            folder = name.substring(0, end);
            if (!folder.endsWith("poi") && !folder.endsWith("entities")) return folder + "/" + file;
        }
        if (folder == null) throw new MissingWorldException("Target world is not present in ZIP.", world);
        return file;
    }

    @Override
    protected InputStream getInputStream(String name, String world) throws IOException, DataException {
        return ChunkZip.read(zip, resolve(name, world), true);
    }

    @Override
    public void close() throws IOException {
        zip.close();
    }

    @Override
    public boolean isValid() {
        var entries = zip.entries();
        while (entries.hasMoreElements()) {
            if (ChunkZip.region(entries.nextElement().getName())) return true;
        }
        return false;
    }
}
