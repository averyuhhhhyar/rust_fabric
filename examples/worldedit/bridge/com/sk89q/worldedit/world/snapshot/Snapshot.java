// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.snapshot;

import com.sk89q.worldedit.world.DataException;
import com.sk89q.worldedit.world.storage.ChunkStore;
import com.sk89q.worldedit.world.storage.FileLegacyChunkStore;
import com.sk89q.worldedit.world.storage.FileMcRegionChunkStore;
import com.sk89q.worldedit.world.storage.ZippedLegacyChunkStore;
import com.sk89q.worldedit.world.storage.ZippedMcRegionChunkStore;
import java.io.File;
import java.io.IOException;
import java.time.ZonedDateTime;
import java.util.Locale;
import java.util.zip.ZipFile;

public class Snapshot implements Comparable<Snapshot> {
    protected File file;
    protected String name;
    protected ZonedDateTime date;
    private final File root;

    public Snapshot(SnapshotRepository repo, String snapshot) {
        root = repo.getDirectory();
        file = new File(root, snapshot);
        name = snapshot;
    }

    enum Kind { DIRECTORY, ZIP, TAR }

    static Kind archive(File file) {
        String lower = file.getName().toLowerCase(Locale.ROOT);
        if (lower.endsWith(".zip")) return Kind.ZIP;
        if (lower.endsWith(".tar") || lower.endsWith(".tar.gz") || lower.endsWith(".tar.bz2")) return Kind.TAR;
        return Kind.DIRECTORY;
    }

    public ChunkStore getChunkStore() throws IOException, DataException {
        if (!SnapshotRepository.inside(root, file)) throw new IOException("Invalid snapshot path");
        return switch (archive(file)) {
            case DIRECTORY -> {
                var region = new FileMcRegionChunkStore(file);
                yield region.isValid() ? region : new FileLegacyChunkStore(file);
            }
            case TAR -> throw new DataException("TrueZIP is required for .tar support");
            case ZIP -> {
                var region = new ZippedMcRegionChunkStore(file);
                try {
                    if (region.isValid()) yield region;
                } catch (RuntimeException | Error failure) {
                    try (region) {
                        throw failure;
                    }
                }
                region.close();
                yield new ZippedLegacyChunkStore(file);
            }
        };
    }

    public boolean containsWorld(String world) {
        if (!SnapshotRepository.inside(root, file)) return false;
        return switch (archive(file)) {
            case DIRECTORY -> file.getName().equalsIgnoreCase(world);
            case TAR -> false;
            case ZIP -> {
                try (var archive = new ZipFile(file)) {
                    yield archive.getEntry(world) != null || archive.getEntry(world + "/level.dat") != null;
                } catch (IOException unreadable) {
                    yield false;
                }
            }
        };
    }

    public String getName() { return name; }
    public File getFile() { return file; }
    public ZonedDateTime getDate() { return date; }
    public void setDate(ZonedDateTime date) { this.date = date; }

    @Override
    public int compareTo(Snapshot other) {
        if (date != null && other.date != null) return date.compareTo(other.date);
        // Preserve the legacy fallback, including its exception on an undated bare filename.
        return name.substring(Math.min(name.indexOf('/'), 0))
            .compareTo(other.name.substring(Math.min(other.name.indexOf('/'), 0)));
    }

    @Override public boolean equals(Object other) {
        return other instanceof Snapshot snapshot && file.equals(snapshot.file);
    }
    @Override public int hashCode() { return file.hashCode(); }
}
