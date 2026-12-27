// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.schematic.backends;

import dev.rustfabric.worldedit.LocalPaths;
import dev.rustfabric.worldedit.SchematicPaths;
import java.io.IOException;
import java.nio.file.Path;
import java.util.HashSet;
import java.util.Set;
import java.util.concurrent.TimeUnit;

/** No watcher thread. Indexes belong to a single configuration and can be invalidated immediately. */
public class PollingSchematicsBackend implements SchematicsBackend {
    private final Path folder;
    private Set<Path> paths;
    private long refreshed;

    private PollingSchematicsBackend(Path folder) { this.folder = folder; }

    public static PollingSchematicsBackend create(Path schematicsFolder) {
        return new PollingSchematicsBackend(schematicsFolder);
    }

    @Override public void init() {}
    @Override public void uninit() { update(); }
    @Override public synchronized void update() { paths = null; }

    @Override public synchronized Set<Path> getPaths() {
        if (paths == null || System.nanoTime() - refreshed >= TimeUnit.SECONDS.toNanos(10)) {
            paths = scan();
            refreshed = System.nanoTime();
        }
        return paths;
    }

    private Set<Path> scan() {
        try {
            var root = LocalPaths.local(folder, "Schematics");
            String rows = SchematicPaths.entries(root.toString());
            if (rows.equals("\n")) return Set.of();
            var files = new HashSet<Path>();
            rows.lines().forEach(name -> files.add(root.resolve(name)));
            return Set.copyOf(files);
        } catch (IOException | IllegalArgumentException unavailable) {
            return Set.of();
        }
    }
}
