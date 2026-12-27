// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import java.io.IOException;
import java.nio.file.FileSystems;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.NoSuchFileException;
import java.nio.file.Path;
import java.nio.file.attribute.BasicFileAttributes;

/** Validate a local storage root. Its owner must keep ancestor directories stable. */
public final class LocalPaths {
    private LocalPaths() {}

    public static Path local(Path root, String kind) throws IOException {
        if (root.getFileSystem() != FileSystems.getDefault()) {
            throw new IllegalArgumentException("Expected a local " + kind.toLowerCase(java.util.Locale.ROOT) + " path");
        }
        Path path = root.toAbsolutePath().normalize();
        if (!Path.of(path.toString()).equals(path)) {
            throw new IllegalArgumentException(kind + " root must be representable as text");
        }
        Path current = path.getRoot();
        for (Path part : path) {
            current = current.resolve(part);
            try {
                if (Files.readAttributes(current, BasicFileAttributes.class, LinkOption.NOFOLLOW_LINKS).isSymbolicLink()) {
                    throw new IllegalArgumentException(kind + " root cannot contain symbolic links");
                }
            } catch (NoSuchFileException missing) {
                break;
            }
        }
        return path;
    }
}
