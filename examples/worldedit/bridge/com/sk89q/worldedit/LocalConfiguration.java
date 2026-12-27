// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit;

import com.sk89q.worldedit.util.io.file.ArchiveNioSupports;
import com.sk89q.worldedit.world.snapshot.SnapshotRepository;
import com.sk89q.worldedit.world.snapshot.experimental.SnapshotDatabase;
import com.sk89q.worldedit.world.snapshot.experimental.fs.FileSystemSnapshotDatabase;
import java.io.File;
import java.io.IOException;
import java.nio.file.Path;

/** Mutable limits supplied by a WorldEdit platform to selectors and expression callers. */
public abstract class LocalConfiguration {
    public java.util.Set<String> disallowedBlocks = new java.util.HashSet<>();
    public String defaultLocaleName = "default";
    public java.util.Locale defaultLocale = java.util.Locale.getDefault();

    public void setDefaultLocaleName(String name) {
        defaultLocaleName = name;
        defaultLocale = name.equals("default") ? java.util.Locale.getDefault()
            : java.util.Locale.forLanguageTag(name.replace('_', '-'));
    }
    public int defaultChangeLimit = -1;
    public int maxChangeLimit = -1;
    public int maxRadius = -1;
    public int maxBrushRadius = 6;
    public int defaultVerticalHeight = 256;
    public int defaultMaxPolygonalPoints = -1;
    public int maxPolygonalPoints = 20;
    public int defaultMaxPolyhedronPoints = -1;
    public int maxPolyhedronPoints = 20;
    public String wandItem = "minecraft:wooden_axe";
    public String navigationWand = "minecraft:compass";
    public int navigationWandMaxDistance = 50;
    public boolean superPickaxeDrop = true;
    public boolean serverSideCUI = true;
    public int calculationTimeout = 100;
    public int maxCalculationTimeout = 300;

    public String saveDir = "schematics";
    public String scriptsDir = "craftscripts";
    public boolean allowSymlinks;
    public boolean snapshotsConfigured;
    public SnapshotRepository snapshotRepo;
    public SnapshotDatabase snapshotDatabase;

    public Path getWorkingDirectoryPath() { return Path.of("."); }

    @Deprecated
    public File getWorkingDirectory() { return getWorkingDirectoryPath().toFile(); }

    public void initializeSnapshotConfiguration(String directory, boolean experimental) {
        snapshotsConfigured = false;
        snapshotRepo = null;
        snapshotDatabase = null;
        if (directory.isEmpty()) return;
        if (experimental) {
            try {
                snapshotDatabase = FileSystemSnapshotDatabase.maybeCreate(
                    Path.of(directory), ArchiveNioSupports.combined());
            } catch (IOException failure) {
                System.getLogger(LocalConfiguration.class.getName()).log(
                    System.Logger.Level.WARNING, "Failed to open snapshotDatabase", failure);
                return;
            }
        } else {
            snapshotRepo = new SnapshotRepository(directory);
        }
        snapshotsConfigured = true;
    }

    public abstract void load();
}
