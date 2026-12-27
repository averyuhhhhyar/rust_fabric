// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.storage;

import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.util.zip.ZipEntry;
import java.util.zip.ZipException;
import java.util.zip.ZipFile;

/** The JVM API exposes the archive handle and retains stream ownership. Never extract entries. */
final class ChunkZip {
    private ChunkZip() {}

    static ZipFile open(File file) throws IOException {
        if (!Files.isRegularFile(file.toPath(), LinkOption.NOFOLLOW_LINKS)) throw new FileNotFoundException();
        return new ZipFile(file);
    }

    static ZipEntry find(ZipFile zip, String name) {
        var exact = zip.getEntry(name);
        return exact != null ? exact : zip.getEntry(name.replace('/', '\\'));
    }

    static InputStream read(ZipFile zip, String file, boolean region) throws IOException, MissingChunkException {
        var entry = find(zip, file);
        if (entry == null && region && file.endsWith(".mca")) {
            entry = find(zip, file.replace(".mca", ".mcr"));
        }
        if (entry == null) throw new MissingChunkException();
        try {
            return zip.getInputStream(entry);
        } catch (ZipException failure) {
            throw new IOException("Failed to read " + file + " in ZIP", failure);
        }
    }

    static String prefix(String folder, String file) {
        return folder.isEmpty() ? file : folder + "/" + file;
    }

    static boolean region(String entry) {
        return entry.endsWith(".mca") || entry.endsWith(".mcr");
    }
}
