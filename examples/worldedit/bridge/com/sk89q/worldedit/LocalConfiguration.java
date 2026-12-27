// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit;

import com.sk89q.worldedit.util.io.file.ArchiveNioSupports;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.registry.LegacyMapper;
import com.sk89q.worldedit.world.snapshot.SnapshotRepository;
import com.sk89q.worldedit.world.snapshot.experimental.SnapshotDatabase;
import com.sk89q.worldedit.world.snapshot.experimental.fs.FileSystemSnapshotDatabase;
import java.io.File;
import java.io.IOException;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Set;

/** Mutable limits supplied by a WorldEdit platform to selectors and expression callers. */
public abstract class LocalConfiguration {
    public boolean profile;
    public boolean traceUnflushedSessions = true;
    public Set<String> disallowedBlocks = new HashSet<>();
    public String shellSaveType = "";
    public int maxSuperPickaxeSize = 5;
    public boolean logCommands;
    public String logFile = "";
    public String logFormat = "[%1$tY-%1$tm-%1$td %1$tH:%1$tM:%1$tS %4$s]: %5$s%6$s%n";
    public boolean registerHelp = true;
    public boolean superPickaxeManyDrop = true;
    public boolean useInventory;
    public boolean useInventoryOverride;
    public boolean useInventoryCreativeOverride;
    public boolean navigationUseGlass = true;
    public int scriptTimeout = 3000;
    public Set<String> allowedDataCycleBlocks = new HashSet<>();
    public boolean showHelpInfo = true;
    public int butcherDefaultRadius = -1;
    public int butcherMaxRadius = -1;
    public boolean extendedYLimit;
    public boolean commandBlockSupport;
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

    /** Missing types are omitted on older or modified game versions. */
    protected String[] getDefaultDisallowedBlocks() {
        String keys = """
            oak_sapling jungle_sapling dark_oak_sapling spruce_sapling birch_sapling acacia_sapling
            black_bed blue_bed brown_bed cyan_bed gray_bed green_bed light_blue_bed light_gray_bed
            lime_bed magenta_bed orange_bed pink_bed purple_bed red_bed white_bed yellow_bed
            powered_rail detector_rail grass short_grass dead_bush moving_piston piston_head sunflower
            rose_bush dandelion poppy brown_mushroom red_mushroom tnt torch fire redstone_wire wheat
            potatoes carrots melon_stem pumpkin_stem beetroots rail lever redstone_torch
            redstone_wall_torch repeater comparator stone_button birch_button acacia_button
            dark_oak_button jungle_button oak_button spruce_button cactus sugar_cane bedrock
            """;
        return Arrays.stream(keys.strip().split("\\s+"))
            .map(name -> "minecraft:" + name)
            .filter(name -> BlockType.REGISTRY.get(name) != null)
            .toArray(String[]::new);
    }

    public String convertLegacyItem(String legacy) {
        if (legacy == null) return null;
        try {
            int colon = legacy.indexOf(':');
            int id = Integer.parseInt(colon < 0 ? legacy : legacy.substring(0, colon));
            byte data = colon < 0 ? 0 : Byte.parseByte(legacy.substring(colon + 1));
            var item = LegacyMapper.getInstance().getItemFromLegacy(id, data);
            if (item != null) return item.id();
        } catch (RuntimeException ignored) {
            // Unknown names and unavailable registries leave the setting unchanged.
        }
        return legacy;
    }

    public abstract void load();
}
