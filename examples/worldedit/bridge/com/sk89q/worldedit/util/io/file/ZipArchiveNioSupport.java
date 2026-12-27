// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.io.file;

import java.io.IOException;
import java.nio.file.FileSystems;
import java.nio.file.Path;
import java.util.Optional;

/** Each open returns a distinct ZIP filesystem owned by the caller. */
public final class ZipArchiveNioSupport implements ArchiveNioSupport {
    private static final ZipArchiveNioSupport INSTANCE = new ZipArchiveNioSupport();
    private ZipArchiveNioSupport() {}

    public static ZipArchiveNioSupport getInstance() { return INSTANCE; }

    @Override
    public Optional<ArchiveDir> tryOpenAsDir(Path archive) throws IOException {
        String name = archive.getFileName().toString();
        if (!name.endsWith(".zip")) return Optional.empty();
        var fs = FileSystems.newFileSystem(archive, getClass().getClassLoader());
        try {
            Path root = ArchiveNioSupports.skipRootSameName(fs.getPath("/"), name.substring(0, name.length() - 4));
            return Optional.of(new ArchiveDir() {
                @Override public Path getPath() { return root; }
                @Override public void close() throws IOException { fs.close(); }
            });
        } catch (IOException | RuntimeException | Error failure) {
            try {
                fs.close();
            } catch (IOException cleanup) {
                failure.addSuppressed(cleanup);
            }
            throw failure;
        }
    }
}
