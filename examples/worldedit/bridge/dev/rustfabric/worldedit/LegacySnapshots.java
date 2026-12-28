// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import com.sk89q.worldedit.world.snapshot.InvalidSnapshotException;
import com.sk89q.worldedit.world.snapshot.Snapshot;
import com.sk89q.worldedit.world.snapshot.SnapshotRepository;
import com.sk89q.worldedit.world.storage.MissingWorldException;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.DirectoryIteratorException;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.time.DateTimeException;
import java.time.Instant;
import java.time.ZoneId;
import java.util.List;

/** One call to the legacy repository, preserving its Calendar parsers and date comparisons. */
public final class LegacySnapshots {
    private LegacySnapshots() {}

    // SnapshotRepository uses File.listFiles. Bound its input before materializing
    // the arrays. As for SnapshotFiles, the owner keeps the backup tree immutable.
    private static int checkDirectory(Path directory, String world, int remaining) throws IOException {
        try (var files = Files.newDirectoryStream(directory)) {
            for (var file : files) {
                if (--remaining < 0) throw new IOException("Legacy snapshot index too large");
                if (world != null && file.getFileName().toString().equalsIgnoreCase(world)
                        && Files.isDirectory(file, LinkOption.NOFOLLOW_LINKS)
                        && !Files.isRegularFile(file.resolve("level.dat"), LinkOption.NOFOLLOW_LINKS)) {
                    remaining = checkDirectory(file, null, remaining);
                }
            }
        }
        return remaining;
    }

    public static String resolve(String root, String world, String action, String name,
                                 String zone, long seconds) {
        if (root.isEmpty()) return "invalid";
        try {
            Path path = Path.of(root);
            for (Path part : path) if (part.toString().equals("..")) return "invalid";
            var local = SnapshotFiles.local(path);
            if (!Files.isDirectory(local, LinkOption.NOFOLLOW_LINKS)) return "missing";
            var repository = new SnapshotRepository(local.toFile());
            if (!action.equals("name")) checkDirectory(local, world, 65_536);
            List<Snapshot> values;
            if (action.equals("list")) {
                values = repository.getSnapshots(true, world);
            } else {
                Snapshot value;
                if (action.equals("name")) {
                    value = repository.getSnapshot(name);
                } else if (action.equals("latest")) {
                    value = repository.getDefaultSnapshot(world);
                } else {
                    var time = Instant.ofEpochSecond(seconds)
                        .atZone(zone.isEmpty() ? ZoneId.systemDefault() : ZoneId.of(zone));
                    value = switch (action) {
                        case "before" -> repository.getSnapshotBefore(time, world);
                        case "after" -> repository.getSnapshotAfter(time, world);
                        default -> throw new IllegalArgumentException("Unknown snapshot query");
                    };
                }
                if (value == null) return "ok\n";
                values = List.of(value);
            }
            var output = new StringBuilder("ok\n");
            int budget = 16 << 20;
            for (Snapshot value : values) {
                String id = value.getName();
                byte[] encoded = SnapshotFiles.encode(id);
                if (encoded.length > 65_536 || id.isEmpty() || id.indexOf('\n') >= 0
                        || id.indexOf('\r') >= 0 || id.indexOf('\t') >= 0) return "invalid";
                budget -= encoded.length + 22;
                if (budget < 0) return "invalid";
                var date = value.getDate();
                if (date != null) output.append(date.toInstant().toEpochMilli());
                output.append('\t').append(id).append('\n');
            }
            return output.toString();
        } catch (MissingWorldException missing) {
            return "missing";
        } catch (IOException | InvalidSnapshotException | UncheckedIOException
                 | DirectoryIteratorException | IllegalArgumentException | DateTimeException
                 | ArithmeticException invalid) {
            return "invalid";
        }
    }
}
