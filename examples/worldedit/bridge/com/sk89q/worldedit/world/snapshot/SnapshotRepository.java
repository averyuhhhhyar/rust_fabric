// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.snapshot;

import com.sk89q.worldedit.world.storage.MissingWorldException;
import dev.rustfabric.worldedit.SnapshotFiles;
import java.io.File;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.InvalidPathException;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.time.ZoneOffset;
import java.time.ZonedDateTime;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.regex.Pattern;

/** Compatibility for callers supplying their own File filters and Calendar parsers. */
public class SnapshotRepository {
    private static final Pattern NAME = Pattern.compile("[-A-Za-z0-9_ .\\\\'$@~!%^*()\\[\\]+{},?]+");

    protected File dir;
    protected List<SnapshotDateParser> dateParsers = new ArrayList<>();

    public SnapshotRepository(File dir) {
        this.dir = dir;
        for (Path part : dir.toPath()) {
            if (part.toString().equals("..")) throw new IllegalArgumentException("Parent snapshot path");
        }
        try {
            SnapshotFiles.local(dir.toPath()).toFile().mkdirs();
        } catch (IOException failure) {
            throw new UncheckedIOException(failure);
        }
        dateParsers.add(new YYMMDDHHIISSParser());
        dateParsers.add(new ModificationTimerParser());
    }

    public SnapshotRepository(String dir) { this(new File(dir)); }
    public File getDirectory() { return dir; }

    static boolean inside(File root, File file) {
        Path base = root.toPath().toAbsolutePath().normalize();
        Path path = file.toPath().toAbsolutePath();
        for (Path part : path) if (part.toString().equals("..")) return false;
        path = path.normalize();
        if (!path.startsWith(base) || path.equals(base)) return false;
        for (Path part : base.relativize(path)) {
            base = base.resolve(part);
            if (Files.isSymbolicLink(base)) return false;
        }
        return true;
    }

    protected boolean isValidSnapshot(File file) {
        if (!inside(dir, file) || !NAME.matcher(file.getName()).matches()) return false;
        if (file.isDirectory()) return Files.isRegularFile(
            file.toPath().resolve("level.dat"), LinkOption.NOFOLLOW_LINKS);
        return file.isFile() && Snapshot.archive(file) != Snapshot.Kind.DIRECTORY;
    }

    public boolean isValidSnapshotName(String name) {
        try {
            if (Path.of(name).isAbsolute()) return false;
            return isValidSnapshot(new File(dir, name));
        } catch (InvalidPathException invalid) {
            return false;
        }
    }

    public Snapshot getSnapshot(String name) throws InvalidSnapshotException {
        if (!isValidSnapshotName(name)) throw new InvalidSnapshotException();
        return new Snapshot(this, name);
    }

    protected void detectDate(Snapshot snapshot) {
        for (var parser : dateParsers) {
            var date = parser.detectDate(snapshot.getFile());
            if (date != null) {
                snapshot.setDate(date.toInstant().atZone(ZoneOffset.UTC));
                return;
            }
        }
        snapshot.setDate(null);
    }

    public List<Snapshot> getSnapshots(boolean newestFirst, String world) throws MissingWorldException {
        File[] entries = dir.listFiles();
        if (entries == null) throw new MissingWorldException(world);
        var snapshots = new ArrayList<Snapshot>();
        for (var file : entries) {
            if (!inside(dir, file)) continue;
            if (isValidSnapshot(file)) {
                var snapshot = new Snapshot(this, file.getName());
                if (snapshot.containsWorld(world)) {
                    detectDate(snapshot);
                    snapshots.add(snapshot);
                }
            } else if (file.isDirectory() && file.getName().equalsIgnoreCase(world)) {
                File[] children = file.listFiles(this::isValidSnapshot);
                if (children == null) throw new MissingWorldException(world);
                for (File child : children) {
                    var snapshot = new Snapshot(this, file.getName() + "/" + child.getName());
                    detectDate(snapshot);
                    snapshots.add(snapshot);
                }
            }
        }
        snapshots.sort(newestFirst ? Collections.reverseOrder() : null);
        return snapshots;
    }

    public Snapshot getDefaultSnapshot(String world) throws MissingWorldException {
        var snapshots = getSnapshots(true, world);
        return snapshots.isEmpty() ? null : snapshots.getFirst();
    }

    public Snapshot getSnapshotAfter(ZonedDateTime date, String world) throws MissingWorldException {
        Snapshot previous = null;
        for (var entry : getSnapshots(true, world)) {
            if (entry.getDate() != null && entry.getDate().compareTo(date) < 0) break;
            previous = entry;
        }
        return previous;
    }

    public Snapshot getSnapshotBefore(ZonedDateTime date, String world) throws MissingWorldException {
        Snapshot previous = null;
        for (var entry : getSnapshots(false, world)) {
            if (entry.getDate().compareTo(date) > 0) break;
            previous = entry;
        }
        return previous;
    }
}
