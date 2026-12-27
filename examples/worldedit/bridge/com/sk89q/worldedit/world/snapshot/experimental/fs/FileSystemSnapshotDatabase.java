// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.snapshot.experimental.fs;

import com.google.common.net.UrlEscapers;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.io.file.ArchiveNioSupport;
import com.sk89q.worldedit.util.io.file.ZipArchiveNioSupport;
import com.sk89q.worldedit.world.DataException;
import com.sk89q.worldedit.world.snapshot.experimental.Snapshot;
import com.sk89q.worldedit.world.snapshot.experimental.SnapshotDatabase;
import com.sk89q.worldedit.world.snapshot.experimental.SnapshotInfo;
import com.sk89q.worldedit.world.storage.MissingChunkException;
import dev.rustfabric.worldedit.NativeNbt;
import dev.rustfabric.worldedit.SnapshotStorage;
import java.io.ByteArrayInputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.net.URI;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.FileSystems;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.NoSuchFileException;
import java.nio.file.Path;
import java.nio.file.attribute.BasicFileAttributes;
import java.time.Instant;
import java.time.ZoneId;
import java.time.ZonedDateTime;
import java.util.Optional;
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
        Path path = root.toAbsolutePath().normalize();
        if (!Path.of(path.toString()).equals(path)) {
            throw new IllegalArgumentException("Snapshot root must be representable as text");
        }
        Path current = path.getRoot();
        for (Path part : path) {
            current = current.resolve(part);
            try {
                if (Files.readAttributes(current, BasicFileAttributes.class, LinkOption.NOFOLLOW_LINKS).isSymbolicLink()) {
                    throw new IllegalArgumentException("Snapshot root cannot contain symbolic links");
                }
            } catch (NoSuchFileException missing) {
                break;
            }
        }
        return path;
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
        directory = encode(this.root.toString());
    }

    public Path getRoot() { return root; }

    @Override
    public String getScheme() { return SCHEME; }

    public static URI createUri(String name) {
        return URI.create(SCHEME + ":" + UrlEscapers.urlFragmentEscaper().escape(name));
    }

    public static ZonedDateTime tryParseDate(Path path) {
        int[] time = new int[6];
        if (SnapshotStorage.civil(encode(path.toString()), time)) {
            return ZonedDateTime.of(time[0], time[1], time[2], time[3], time[4], time[5], 0, ZoneId.systemDefault());
        }
        if (!Files.exists(path)) throw new IllegalStateException("Could not detect date of " + path);
        try {
            return Files.getLastModifiedTime(path).toInstant().atZone(ZoneId.systemDefault());
        } catch (IOException cause) {
            throw new UncheckedIOException(cause);
        }
    }

    @Override
    public Optional<Snapshot> getSnapshot(URI name) throws IOException {
        if (!name.getScheme().equals(SCHEME)) return Optional.empty();
        ByteBuffer result = metadata(name.getSchemeSpecificPart(), false);
        if (!result.hasRemaining()) return Optional.empty();
        SnapshotInfo info = next(result);
        if (result.hasRemaining()) throw new IOException("Multiple records for a single snapshot");
        return Optional.of(new StoredSnapshot(directory, info));
    }

    @Override
    public Stream<SnapshotInfo> getSnapshotInfos(String worldName) throws IOException {
        ByteBuffer result = metadata(worldName, true);
        var infos = Stream.<SnapshotInfo>builder();
        while (result.hasRemaining()) infos.add(next(result));
        return infos.build();
    }

    private static byte[] encode(String path) {
        if (path.length() > 65536 || !StandardCharsets.UTF_8.newEncoder().canEncode(path)) {
            throw new IllegalArgumentException("Invalid snapshot path");
        }
        return path.getBytes(StandardCharsets.UTF_8);
    }

    private ByteBuffer metadata(String query, boolean list) throws IOException {
        byte[] key = encode(query);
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

    private static SnapshotInfo next(ByteBuffer data) throws IOException {
        if (data.remaining() < 17) throw new IOException("Incomplete snapshot record");
        int size = data.getInt();
        if (size < 1 || size > data.remaining() - 13) throw new IOException("Invalid snapshot identifier");
        String id = new String(data.array(), data.position(), size, StandardCharsets.UTF_8);
        data.position(data.position() + size);
        ZoneId zone = ZoneId.systemDefault();
        ZonedDateTime time = switch (data.get()) {
            case 0 -> ZonedDateTime.of(data.getChar(), data.getChar(), data.getChar(),
                data.getChar(), data.getChar(), data.getChar(), 0, zone);
            case 1 -> Instant.ofEpochSecond(data.getLong(), data.getInt()).atZone(zone);
            default -> throw new IOException("Unknown snapshot timestamp format");
        };
        return SnapshotInfo.create(createUri(id), time);
    }

    private static final class StoredSnapshot implements Snapshot {
        private final byte[] directory;
        private final byte[] key;
        private final SnapshotInfo info;
        private volatile boolean closed;

        StoredSnapshot(byte[] directory, SnapshotInfo info) {
            this.directory = directory;
            this.info = info;
            key = encode(info.getName().getSchemeSpecificPart());
        }

        @Override
        public SnapshotInfo getInfo() { return info; }

        @Override
        public LinCompoundTag getChunkTag(BlockVector3 position) throws DataException, IOException {
            if (closed) throw new IOException("Snapshot closed");
            ByteBuffer result = receive(64 << 10, 64 << 20,
                out -> SnapshotStorage.chunk(directory, key, position.x(), position.z(), out));
            if (!result.hasRemaining()) throw new MissingChunkException();
            var bytes = new ByteArrayInputStream(result.array(), 0, result.remaining());
            try (var input = new DataInputStream(bytes)) {
                return NativeNbt.readRoot(input).value();
            }
        }

        @Override
        public void close() { closed = true; }
    }
}
