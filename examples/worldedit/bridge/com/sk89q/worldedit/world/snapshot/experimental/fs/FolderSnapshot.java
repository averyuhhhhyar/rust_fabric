// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.snapshot.experimental.fs;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.io.Closer;
import com.sk89q.worldedit.world.DataException;
import com.sk89q.worldedit.world.snapshot.experimental.Snapshot;
import com.sk89q.worldedit.world.snapshot.experimental.SnapshotInfo;
import com.sk89q.worldedit.world.storage.LegacyChunkStore;
import com.sk89q.worldedit.world.storage.McRegionChunkStore;
import com.sk89q.worldedit.world.storage.McRegionReader;
import com.sk89q.worldedit.world.storage.MissingChunkException;
import dev.rustfabric.worldedit.NativeNbt;
import dev.rustfabric.worldedit.SnapshotFiles;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.FileSystems;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Optional;
import org.enginehub.linbus.tree.LinCompoundTag;

/** A caller-owned directory. Local backups use the same bounded Rust reader as the database. */
public class FolderSnapshot implements Snapshot {
    private final SnapshotInfo info;
    private final Path folder;
    private final Closer callback;
    private final byte[] directory;
    private final byte[] key;
    private volatile Optional<Path> region;

    public FolderSnapshot(SnapshotInfo info, Path folder, Closer closeCallback) {
        this.info = info;
        this.folder = folder.toAbsolutePath();
        callback = closeCallback;
        var fs = folder.getFileSystem();
        if (fs == FileSystems.getDefault()) {
            try {
                Path local = SnapshotFiles.local(this.folder);
                if (local.getParent() == null) throw new IllegalArgumentException("Expected a world directory");
                directory = FileSystemSnapshotDatabase.encode(local.getParent().toString());
                key = FileSystemSnapshotDatabase.encode(local.getFileName().toString());
            } catch (IOException cause) {
                throw new UncheckedIOException(cause);
            }
        } else if ("jdk.zipfs".equals(fs.provider().getClass().getModule().getName())) {
            // A caller-provided ZipFS might not have a local filename. Do not
            // reopen the archive or replace the folder chosen by the caller.
            directory = null;
            key = null;
        } else {
            throw new IllegalArgumentException("Only local and JDK ZIP folders are supported");
        }
    }

    public Path getFolder() { return folder; }
    @Override public SnapshotInfo getInfo() { return info; }

    @Override
    public LinCompoundTag getChunkTag(BlockVector3 position) throws IOException, DataException {
        if (directory != null) return FileSystemSnapshotDatabase.chunk(directory, key, position);
        var pos = position.toBlockVector2();
        var current = region;
        if (current == null) region = current = findRegion();
        if (current.isEmpty()) {
            var legacy = folder.resolve(LegacyChunkStore.getFilename(pos, "/"));
            if (!Files.isRegularFile(legacy)) throw new MissingChunkException();
            return SnapshotFiles.readLegacy(Files.newInputStream(legacy)).value();
        }
        String name = McRegionChunkStore.getFilename(pos);
        Path path = current.get().resolve(name);
        if (!Files.exists(path)) path = current.get().resolve(name.replace(".mca", ".mcr"));
        if (!Files.isRegularFile(path)) throw new MissingChunkException();
        try (var input = Files.newInputStream(path)) {
            var reader = new McRegionReader(input);
            try (var data = new DataInputStream(reader.getChunkInputStream(pos))) {
                return NativeNbt.readRoot(data).value();
            }
        }
    }

    private Optional<Path> findRegion() throws IOException {
        Path direct = folder.resolve("region");
        if (Files.isDirectory(direct)) return Optional.of(direct);
        if (Files.exists(direct)) throw new IllegalStateException("Region folder is actually a file");
        boolean loose = false;
        try (var entries = Files.newDirectoryStream(folder)) {
            for (Path child : entries) {
                String name = child.getFileName().toString();
                if (name.startsWith("DIM") && Files.isDirectory(child.resolve("region"))) {
                    return Optional.of(child.resolve("region"));
                }
                if (name.startsWith("r") && (name.endsWith(".mca") || name.endsWith(".mcr"))
                        && Files.isRegularFile(child)) loose = true;
            }
        }
        return loose ? Optional.of(folder) : Optional.empty();
    }

    @Override
    public void close() throws IOException {
        if (callback != null) callback.close();
    }
}
