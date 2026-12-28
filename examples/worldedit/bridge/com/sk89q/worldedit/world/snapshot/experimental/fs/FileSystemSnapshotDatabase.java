// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.snapshot.experimental.fs;

import com.google.common.net.UrlEscapers;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.io.file.ArchiveNioSupport;
import com.sk89q.worldedit.util.io.file.ZipArchiveNioSupport;
import com.sk89q.worldedit.util.time.FileNameDateTimeParser;
import com.sk89q.worldedit.util.time.ModificationDateTimeParser;
import com.sk89q.worldedit.util.time.SnapshotDateTimeParser;
import com.sk89q.worldedit.world.DataException;
import com.sk89q.worldedit.world.snapshot.experimental.Snapshot;
import com.sk89q.worldedit.world.snapshot.experimental.SnapshotDatabase;
import com.sk89q.worldedit.world.snapshot.experimental.SnapshotInfo;
import com.sk89q.worldedit.world.storage.MissingChunkException;
import dev.rustfabric.worldedit.NativeNbt;
import dev.rustfabric.worldedit.SnapshotFiles;
import dev.rustfabric.worldedit.SnapshotStorage;
import java.io.ByteArrayInputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.net.URI;
import java.nio.ByteBuffer;
import java.nio.file.FileSystems;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.ZonedDateTime;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.ServiceLoader;
import java.util.function.ToIntFunction;
import java.util.stream.Stream;
import org.enginehub.linbus.tree.LinCompoundTag;

/** The Rust database owns all traversal, validation, decompression and file handles. */
public class FileSystemSnapshotDatabase implements SnapshotDatabase {
    private static final String SCHEME = "snapfs";
    private final Path root;
    private final byte[] directory;

    public static FileSystemSnapshotDatabase maybeCreate(Path root, ArchiveNioSupport archives) throws IOException {
        Path checked = validate(root, archives);
        Files.createDirectories(checked);
        return new FileSystemSnapshotDatabase(checked, archives);
    }

    // The caller selects a trusted, stable root. Never follow a root symlink
    // or create directories for a provider the native reader cannot use.
    private static Path validate(Path root, ArchiveNioSupport archives) throws IOException {
        if (root.getFileSystem() != FileSystems.getDefault() || archives != ZipArchiveNioSupport.getInstance()) {
            throw new IllegalArgumentException("Only local directories and ZIP snapshots are supported");
        }
        return SnapshotFiles.local(root);
    }

    public FileSystemSnapshotDatabase(Path root, ArchiveNioSupport archives) {
        try {
            Path checked = validate(root, archives);
            if (!Files.isDirectory(checked)) throw new IllegalArgumentException("Database root is not a directory");
            this.root = checked.toRealPath();
            if (!this.root.equals(checked)) throw new IllegalArgumentException("Snapshot root has changed");
        } catch (IOException cause) {
            throw new RuntimeException("Failed to resolve snapshot database path", cause);
        }
        directory = SnapshotFiles.encode(this.root.toString());
    }

    public Path getRoot() { return root; }

    @Override
    public String getScheme() { return SCHEME; }

    public static URI createUri(String name) {
        return URI.create(SCHEME + ":" + UrlEscapers.urlFragmentEscaper().escape(name));
    }

    // Only direct Java date lookups run classpath parsers. Native database
    // enumeration never hands paths to extensions during a directory walk.
    private static final class Dates {
        private static final List<SnapshotDateTimeParser> PARSERS = load();

        private static List<SnapshotDateTimeParser> load() {
            var parsers = new ArrayList<SnapshotDateTimeParser>();
            parsers.add(FileNameDateTimeParser.getInstance());
            ServiceLoader.load(SnapshotDateTimeParser.class).forEach(parsers::add);
            parsers.add(ModificationDateTimeParser.getInstance());
            return List.copyOf(parsers);
        }
    }

    public static ZonedDateTime tryParseDate(Path path) {
        for (var parser : Dates.PARSERS) {
            var date = parser.detectDateTime(path);
            if (date != null) return date;
        }
        throw new IllegalStateException("Could not detect date of " + path);
    }

    @Override
    public Optional<Snapshot> getSnapshot(URI name) throws IOException {
        if (!name.getScheme().equals(SCHEME)) return Optional.empty();
        ByteBuffer result = metadata(name.getSchemeSpecificPart(), false);
        if (!result.hasRemaining()) return Optional.empty();
        SnapshotInfo info = SnapshotFiles.readInfo(result);
        if (result.hasRemaining()) throw new IOException("Multiple records for a single snapshot");
        return Optional.of(new StoredSnapshot(directory, info));
    }

    @Override
    public Stream<SnapshotInfo> getSnapshotInfos(String worldName) throws IOException {
        ByteBuffer result = metadata(worldName, true);
        var infos = Stream.<SnapshotInfo>builder();
        while (result.hasRemaining()) infos.add(SnapshotFiles.readInfo(result));
        return infos.build();
    }

    private ByteBuffer metadata(String query, boolean list) throws IOException {
        byte[] key = SnapshotFiles.encode(query);
        return receive(4096, 16 << 20, out -> SnapshotStorage.index(directory, key, list, out));
    }

    // A size hint is valid for one retry only. Files may change between calls.
    private static ByteBuffer receive(int initial, int limit, ToIntFunction<byte[]> read) throws IOException {
        byte[] bytes = new byte[initial];
        int size = read.applyAsInt(bytes);
        if (size > bytes.length && size <= limit) {
            bytes = new byte[size];
            size = read.applyAsInt(bytes);
        }
        if (size < 0 || size > bytes.length) throw new IOException("Invalid or changing snapshot data");
        return ByteBuffer.wrap(bytes, 0, size);
    }

    static LinCompoundTag chunk(byte[] directory, byte[] key, BlockVector3 position)
            throws DataException, IOException {
        ByteBuffer result = receive(64 << 10, 64 << 20,
            out -> SnapshotStorage.chunk(directory, key, position.x(), position.z(), out));
        if (!result.hasRemaining()) throw new MissingChunkException();
        var bytes = new ByteArrayInputStream(result.array(), 0, result.remaining());
        try (var input = new DataInputStream(bytes)) {
            return NativeNbt.readRoot(input).value();
        }
    }

    private static final class StoredSnapshot implements Snapshot {
        private final byte[] directory;
        private final byte[] key;
        private final SnapshotInfo info;
        private volatile boolean closed;

        StoredSnapshot(byte[] directory, SnapshotInfo info) {
            this.directory = directory;
            this.info = info;
            key = SnapshotFiles.encode(info.getName().getSchemeSpecificPart());
        }

        @Override
        public SnapshotInfo getInfo() { return info; }

        @Override
        public LinCompoundTag getChunkTag(BlockVector3 position) throws DataException, IOException {
            if (closed) throw new IOException("Snapshot closed");
            return chunk(directory, key, position);
        }

        @Override
        public void close() { closed = true; }
    }
}
