package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.io.Closer;
import com.sk89q.worldedit.util.io.ForwardSeekableInputStream;
import com.sk89q.worldedit.util.time.FileNameDateTimeParser;
import com.sk89q.worldedit.util.time.ModificationDateTimeParser;
import com.sk89q.worldedit.util.time.SnapshotDateTimeParser;
import com.sk89q.worldedit.world.NullWorld;
import com.sk89q.worldedit.world.snapshot.InvalidSnapshotException;
import com.sk89q.worldedit.world.snapshot.SnapshotRepository;
import com.sk89q.worldedit.world.snapshot.experimental.SnapshotInfo;
import com.sk89q.worldedit.world.snapshot.experimental.fs.FileSystemSnapshotDatabase;
import com.sk89q.worldedit.world.snapshot.experimental.fs.FolderSnapshot;
import com.sk89q.worldedit.world.storage.FileLegacyChunkStore;
import com.sk89q.worldedit.world.storage.FileMcRegionChunkStore;
import com.sk89q.worldedit.world.storage.LegacyChunkStore;
import com.sk89q.worldedit.world.storage.McRegionChunkStore;
import com.sk89q.worldedit.world.storage.McRegionReader;
import com.sk89q.worldedit.world.storage.MissingWorldException;
import com.sk89q.worldedit.world.storage.NBTConversions;
import com.sk89q.worldedit.world.storage.ZippedLegacyChunkStore;
import com.sk89q.worldedit.world.storage.ZippedMcRegionChunkStore;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.URI;
import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.DateTimeException;
import java.time.ZoneId;
import java.time.ZonedDateTime;
import java.util.Arrays;
import java.util.Comparator;
import java.util.HexFormat;
import java.util.List;
import java.util.zip.GZIPOutputStream;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;
import org.enginehub.linbus.tree.LinDoubleTag;
import org.enginehub.linbus.tree.LinListTag;
import org.enginehub.linbus.tree.LinTagType;

/** A single negative-coordinate chunk in both legacy and region storage. */
public final class SnapshotStreamChecks {
    private SnapshotStreamChecks() {}

    public static void main(String[] args) throws Exception {
        var pos = BlockVector2.at(-1, -65);
        System.out.println("RF_RESULT path " + LegacyChunkStore.getFilename(pos, "/"));
        var edge = BlockVector2.at(Integer.MIN_VALUE, Integer.MAX_VALUE);
        System.out.println("RF_RESULT edge " + LegacyChunkStore.getFilename(edge, "|"));

        // A named NBT root with one integer X = 42.
        byte[] nbt = {10, 0, 0, 3, 0, 1, 'X', 0, 0, 0, 42, 0};
        var compressed = new ByteArrayOutputStream();
        try (var gzip = new GZIPOutputStream(compressed)) {
            gzip.write(nbt);
        }
        byte[] payload = compressed.toByteArray();
        var stream = new ByteArrayInputStream(payload) {
            int closes;
            @Override public void close() throws IOException {
                closes++;
                super.close();
            }
        };
        var store = new LegacyChunkStore() {
            @Override public boolean isValid() { return true; }
            @Override protected InputStream getInputStream(String first, String second, String name) {
                assert first.equals("1r") && second.equals("1r") && name.equals("c.-1.-1t.dat");
                return stream;
            }
        };
        assert store.getChunkData(pos, null) != null;
        assert stream.closes == 1;
        System.out.println("RF_RESULT closes " + stream.closes);

        // (-1, -65) maps to the last header slot. Two sectors precede the payload.
        var region = ByteBuffer.allocate(3 * 4096);
        region.putInt(4096 - 4, (2 << 8) | 1);
        region.position(8192).putInt(1 + payload.length).put((byte) 1).put(payload);
        try (var reader = new McRegionReader(new ByteArrayInputStream(region.array()));
             var result = reader.getChunkInputStream(pos)) {
            assert reader.hasChunk(31, 31) && !reader.hasChunk(0, 0);
            byte[] actual = result.readAllBytes();
            assert Arrays.equals(nbt, actual);
            System.out.println("RF_RESULT chunk " + HexFormat.of().formatHex(actual));
        }

        storage(pos, payload, region.array());
        try (var input = new ForwardSeekableInputStream(new ByteArrayInputStream(payload))) {
            input.seek(1);
            assert input.read() == 0x8b;
            try {
                input.seek(0);
                throw new AssertionError("Backward seek succeeded");
            } catch (IOException expected) {
                System.out.println("RF_RESULT seek " + expected.getMessage());
            }
        }
    }

    private static void dates(Path archive) throws IOException {
        SnapshotDateTimeParser names = FileNameDateTimeParser.getInstance();
        SnapshotDateTimeParser modified = ModificationDateTimeParser.getInstance();
        assert names == FileNameDateTimeParser.getInstance();
        assert modified == ModificationDateTimeParser.getInstance();
        var zone = ZoneId.systemDefault();
        var backup = Path.of("2020-1-3", "未保存", "2024_2_29T7-08_09.zip");
        var leap = ZonedDateTime.of(2024, 2, 29, 7, 8, 9, 0, zone);
        assert names.detectDateTime(backup).equals(leap);
        assert FileSystemSnapshotDatabase.tryParseDate(backup).equals(leap);
        assert names.detectDateTime(Path.of("2024 2 29T10-05", "region"))
                .equals(ZonedDateTime.of(2024, 2, 29, 0, 0, 0, 0, zone));
        assert names.detectDateTime(archive) == null;
        var timestamp = Files.getLastModifiedTime(archive).toInstant().atZone(zone);
        assert modified.detectDateTime(archive).equals(timestamp);
        assert FileSystemSnapshotDatabase.tryParseDate(archive).equals(timestamp);
        var missing = archive.resolveSibling("absent.zip");
        assert modified.detectDateTime(missing) == null;
        try {
            FileSystemSnapshotDatabase.tryParseDate(missing);
            throw new AssertionError("Invented snapshot date");
        } catch (IllegalStateException expected) {
            assert expected.getMessage().equals("Could not detect date of " + missing);
        }
        for (String invalid : List.of("2023-02-29", "2024-01-01T24-0-0.zip")) {
            try {
                FileSystemSnapshotDatabase.tryParseDate(Path.of("2020-1-3", invalid));
                throw new AssertionError("Invalid date fell back to parent");
            } catch (DateTimeException expected) {
                assert expected.getMessage() != null;
            }
        }
    }

    private static void storage(BlockVector2 pos, byte[] payload, byte[] region) throws Exception {
        var world = NullWorld.getInstance();
        var location = NBTConversions.toLocation(world,
            LinListTag.of(LinTagType.doubleTag(), List.of(LinDoubleTag.of(-0.5))),
            LinListTag.empty(LinTagType.floatTag()));
        assert location.getX() == -0.5 && location.getZ() == 0 && location.getPitch() == 0;
        String name = McRegionChunkStore.getFilename(pos);
        assert name.equals("r.-1.-3.mca");
        var root = Files.createTempDirectory(Path.of("."), "region-");
        try {
            String legacy = LegacyChunkStore.getFilename(pos, "/");
            Path file = root.resolve(legacy);
            Files.createDirectories(file.getParent());
            Files.write(file, payload);
            Files.write(Files.createDirectory(root.resolve("region")).resolve("r.-1.-3.mcr"), region);
            var archive = root.resolve("world.zip");
            try (var zip = new ZipOutputStream(Files.newOutputStream(archive))) {
                zip.putNextEntry(new ZipEntry("backup/level.dat"));
                zip.putNextEntry(new ZipEntry("backup/" + legacy));
                zip.write(payload);
                zip.putNextEntry(new ZipEntry("backup/region/" + name));
                zip.write(region);
            }
            dates(archive);
            var repo = new SnapshotRepository(root.toFile());
            var latest = repo.getDefaultSnapshot("backup");
            assert latest.getName().equals("world.zip") && latest.getDate() != null;
            try {
                repo.getSnapshot("missing.zip");
                throw new AssertionError("Accepted a missing snapshot");
            } catch (InvalidSnapshotException expected) {
                assert !repo.isValidSnapshotName("missing.zip");
            }
            var info = SnapshotInfo.create(URI.create("snapfs:world"), ZonedDateTime.parse("2023-01-17T00:00Z"));
            try (var oldDisk = new FileLegacyChunkStore(root.toFile());
                 var oldZip = new ZippedLegacyChunkStore(archive.toFile(), "backup");
                 var disk = new FileMcRegionChunkStore(root.toFile());
                 var zip = new ZippedMcRegionChunkStore(archive.toFile(), "backup/region");
                 var missing = new ZippedMcRegionChunkStore(archive.toFile());
                 var folder = new FolderSnapshot(info, root, Closer.create())) {
                assert oldDisk.getChunkData(pos, world).equals(oldZip.getChunkData(pos, world));
                assert disk.isValid() && zip.isValid();
                var chunk = disk.getChunkData(pos, world);
                assert folder.getInfo() == info;
                assert folder.getChunkTag(BlockVector3.at(pos.x(), 0, pos.z())).equals(chunk);
                assert chunk.value().containsKey("X") && chunk.equals(zip.getChunkData(pos, world));
                try {
                    missing.getChunkData(pos, world);
                    throw new AssertionError("Selected a different world");
                } catch (MissingWorldException expected) {
                    assert expected.getWorldName().equals(world.getName());
                }
            }
        } finally {
            try (var paths = Files.walk(root)) {
                for (var path : paths.sorted(Comparator.reverseOrder()).toList()) Files.delete(path);
            }
        }
    }
}
