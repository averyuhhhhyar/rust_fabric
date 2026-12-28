// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.io.file;

import java.io.IOException;
import java.nio.file.FileSystems;
import java.nio.file.FileVisitResult;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.SimpleFileVisitor;
import java.nio.file.attribute.BasicFileAttributes;
import java.nio.file.attribute.FileAttribute;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.stream.Stream;

/** Local file operations for caller-owned directories with stable parent paths. */
public class SafeFiles {
    private SafeFiles() {}

    public static Stream<Path> noLeakFileList(Path directory) throws IOException {
        try (var entries = Files.list(directory)) {
            return entries.toList().stream();
        }
    }

    public static String canonicalFileName(Path path) {
        String name = path.getFileName().toString();
        return name.endsWith("/") ? name.substring(0, name.length() - 1) : name;
    }

    public static FileAttribute<?>[] getOwnerOnlyFileAttributes(AttributeTarget target) {
        String mode = switch (target) {
            case FILE -> "rw-------";
            case DIRECTORY -> "rwx------";
        };
        if (!FileSystems.getDefault().supportedFileAttributeViews().contains("posix")) {
            return new FileAttribute<?>[0];
        }
        return new FileAttribute<?>[] {PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString(mode))};
    }

    private static void checkParents(Path path) throws IOException {
        Path root = path.toAbsolutePath();
        if (root.getParent() == null || path.toString().isEmpty() || root.endsWith(".")) {
            throw new IOException("Expected a named path");
        }
        for (Path part : root) {
            if (part.toString().equals("..")) throw new IOException("Parent traversal in " + path);
        }
        for (Path parent = root.getParent(); parent != null; parent = parent.getParent()) {
            if (Files.isSymbolicLink(parent)) throw new IOException("Symbolic link in " + path);
        }
    }

    public static void tryHardToDelete(Path path) throws IOException {
        checkParents(path);
        delete(path);
    }

    private static void delete(Path path) throws IOException {
        try {
            Files.deleteIfExists(path);
        } catch (IOException first) {
            try {
                Thread.sleep(10);
            } catch (InterruptedException interrupted) {
                Thread.currentThread().interrupt();
            }
            try {
                Files.deleteIfExists(path);
            } catch (IOException second) {
                var failure = new IOException("Failed to delete " + path, second);
                failure.addSuppressed(first);
                throw failure;
            }
        }
    }

    public static void tryHardToDeleteDir(Path directory) throws IOException {
        checkParents(directory);
        if (Files.notExists(directory, LinkOption.NOFOLLOW_LINKS)) return;
        if (!Files.isDirectory(directory, LinkOption.NOFOLLOW_LINKS)) {
            throw new IOException(directory + " is not a directory");
        }
        // No FOLLOW_LINKS. A link inside the tree is removed as a leaf.
        Files.walkFileTree(directory, new SimpleFileVisitor<>() {
            @Override public FileVisitResult visitFile(Path file, BasicFileAttributes attributes) throws IOException {
                delete(file);
                return FileVisitResult.CONTINUE;
            }

            @Override public FileVisitResult postVisitDirectory(Path path, IOException failure) throws IOException {
                if (failure != null) throw failure;
                delete(path);
                return FileVisitResult.CONTINUE;
            }
        });
    }
}
