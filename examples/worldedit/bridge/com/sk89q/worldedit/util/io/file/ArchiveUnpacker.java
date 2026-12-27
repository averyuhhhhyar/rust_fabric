// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.io.file;

import dev.rustfabric.worldedit.LanguageAssets;
import dev.rustfabric.worldedit.LocalPaths;
import java.io.IOException;
import java.io.InputStream;
import java.net.URL;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.Comparator;
import java.util.HexFormat;
import java.util.zip.CRC32;
import java.util.zip.ZipFile;

/** Extract local language archives into an owner-controlled directory. */
public final class ArchiveUnpacker {
    private static final int MIB = 1 << 20;
    private static final String DONE = ".unpack_finished";
    private static final Object PUBLISH = new Object();
    private final Path root;

    public ArchiveUnpacker(Path unpackDir) throws IOException {
        root = LocalPaths.local(unpackDir, "Translation cache");
        Files.createDirectories(root);
    }

    public Path unpackArchive(URL archiveUrl) throws IOException {
        LocalPaths.local(root, "Translation cache");
        var work = Files.createTempDirectory(root, ".unpack-");
        try {
            var file = work.resolve("data.zip");
            Path destination = root.resolve(copy(archiveUrl, file));
            synchronized (PUBLISH) {
                if (published(destination)) return destination;
            }
            var content = Files.createDirectory(work.resolve("data"));
            extract(file, content);
            Files.createFile(content.resolve(DONE));
            synchronized (PUBLISH) {
                if (!published(destination)) Files.move(content, destination);
                return destination;
            }
        } finally {
            // Only remove this call's unpublished staging files.
            try (var files = Files.walk(work)) {
                for (var path : files.sorted(Comparator.reverseOrder()).toList()) Files.delete(path);
            }
        }
    }

    private static boolean published(Path destination) throws IOException {
        if (!Files.exists(destination, LinkOption.NOFOLLOW_LINKS)) return false;
        LocalPaths.local(destination, "Translation cache");
        if (!Files.isRegularFile(destination.resolve(DONE), LinkOption.NOFOLLOW_LINKS)) {
            throw new IOException("Incomplete translation cache");
        }
        return true;
    }

    private static String copy(URL archive, Path file) throws IOException {
        final MessageDigest digest;
        try {
            digest = MessageDigest.getInstance("SHA-256");
        } catch (NoSuchAlgorithmException impossible) {
            throw new AssertionError(impossible);
        }
        try (InputStream in = LanguageAssets.open(archive);
                var out = Files.newOutputStream(file, StandardOpenOption.CREATE_NEW)) {
            byte[] buffer = new byte[8192];
            int remaining = 8 * MIB;
            for (int n; (n = in.read(buffer)) != -1;) {
                remaining -= n;
                if (remaining < 0) throw new IOException("Language archive is too large");
                digest.update(buffer, 0, n);
                out.write(buffer, 0, n);
            }
        }
        return HexFormat.of().formatHex(digest.digest());
    }

    private static void extract(Path file, Path content) throws IOException {
        try (var zip = new ZipFile(file.toFile())) {
            if (zip.size() > 2048) throw new IOException("Too many archive entries");
            var entries = zip.entries();
            int remaining = 32 * MIB;
            while (entries.hasMoreElements()) {
                var entry = entries.nextElement();
                String name = entry.getName();
                String[] parts = name.split("/");
                if (name.length() > 512 || name.startsWith("/") || name.contains("\\") || name.contains(":")
                        || parts.length > 16 || parts.length == 0 || parts[0].equals(DONE)) {
                    throw new IOException("Invalid archive path");
                }
                Path path = content;
                for (var part : parts) {
                    if (part.isEmpty() || part.equals(".") || part.equals("..")) {
                        throw new IOException("Unsafe archive path");
                    }
                    path = path.resolve(part);
                }
                if (entry.isDirectory()) {
                    Files.createDirectories(path);
                    continue;
                }
                int cap = Math.min(2 * MIB, remaining);
                if (entry.getSize() > cap) throw new IOException("Oversized archive entry");
                Files.createDirectories(path.getParent());
                try (var in = zip.getInputStream(entry)) {
                    var data = in.readNBytes(cap + 1);
                    var crc = new CRC32();
                    crc.update(data);
                    if (data.length != entry.getSize() || crc.getValue() != entry.getCrc()) {
                        throw new IOException("Invalid archive entry");
                    }
                    remaining -= data.length;
                    Files.write(path, data, StandardOpenOption.CREATE_NEW);
                }
            }
        }
    }
}
