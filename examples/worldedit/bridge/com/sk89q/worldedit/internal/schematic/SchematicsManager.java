// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.schematic;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.internal.schematic.backends.PollingSchematicsBackend;
import com.sk89q.worldedit.internal.schematic.backends.SchematicsBackend;
import dev.rustfabric.worldedit.LocalPaths;
import dev.rustfabric.worldedit.SchematicPaths;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Objects;
import java.util.Set;

/** A local index of names. The command store opens the actual files under its own directory handle. */
public class SchematicsManager {
    private final WorldEdit worldEdit;
    private Path root;
    private SchematicsBackend backend;
    private long generation;

    public SchematicsManager(WorldEdit worldEdit) { this.worldEdit = worldEdit; }

    public void init() {
        long current;
        synchronized (this) {
            reset();
            current = generation;
        }
        // Never hold a registry lock while calling a configuration provider.
        var config = worldEdit.getConfiguration();
        String requested = config.saveDir;
        if (!StandardCharsets.UTF_8.newEncoder().canEncode(requested)) {
            throw new IllegalArgumentException("Invalid schematic-save-dir");
        }
        String name = SchematicPaths.directory(requested);
        if (name.isEmpty()) throw new IllegalArgumentException("Invalid schematic-save-dir");
        Path target = config.getWorkingDirectoryPath().resolve(name);
        synchronized (this) {
            // The provider may have reloaded or detached during the call above.
            if (generation != current) return;
            try {
                var folder = LocalPaths.local(target, "Schematics");
                Files.createDirectories(folder);
                root = folder.toRealPath();
                backend = PollingSchematicsBackend.create(root);
                backend.init();
            } catch (IOException failure) {
                throw new RuntimeException("Failed to create schematics directory", failure);
            }
        }
    }

    private void reset() {
        generation++;
        if (backend != null) backend.uninit();
        backend = null;
    }

    public synchronized void uninit() { reset(); }

    // Upstream keeps the last root for inspection after uninit, but disables new listings.
    public synchronized Path getRoot() { return Objects.requireNonNull(root, "not initialized"); }
    public synchronized Set<Path> getSchematicPaths() { return Objects.requireNonNull(backend).getPaths(); }
    public synchronized void update() { Objects.requireNonNull(backend).update(); }
}
