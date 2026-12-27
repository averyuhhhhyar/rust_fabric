// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.storage;

import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.io.InputStream;
import java.nio.channels.Channels;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;

/** Read through local filesystem providers only. The caller keeps the root and its contents immutable. */
final class ChunkFiles {
    private ChunkFiles() {}

    static Path directory(Path parent, String component) throws FileNotFoundException {
        Path child = child(parent, component);
        if (!Files.isDirectory(child, LinkOption.NOFOLLOW_LINKS)) throw new FileNotFoundException();
        return child;
    }

    private static Path child(Path parent, String name) throws FileNotFoundException {
        if (name.isEmpty() || name.equals(".") || name.equals("..") || name.indexOf('/') >= 0
                || name.indexOf('\\') >= 0 || name.indexOf(':') >= 0) throw new FileNotFoundException();
        return parent.resolve(name);
    }

    static Path root(File file) throws FileNotFoundException {
        Path path = file.toPath();
        if (!Files.isDirectory(path, LinkOption.NOFOLLOW_LINKS)) throw new FileNotFoundException();
        return path;
    }

    static InputStream open(Path parent, String name) throws IOException {
        Path path = child(parent, name);
        if (!Files.isRegularFile(path, LinkOption.NOFOLLOW_LINKS)) throw new FileNotFoundException();
        return Channels.newInputStream(Files.newByteChannel(path, StandardOpenOption.READ, LinkOption.NOFOLLOW_LINKS));
    }
}
