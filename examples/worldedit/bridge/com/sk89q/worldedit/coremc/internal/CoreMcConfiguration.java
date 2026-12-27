// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.world.block.BlockType;
import dev.rustfabric.worldedit.PlatformSettings;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.HashSet;

/** Numeric limits and permission flags from the same bounded Rust parser as the commands. */
public final class CoreMcConfiguration extends LocalConfiguration {
    public boolean creativeEnable;
    public boolean cheatMode;
    private final Path workingDir;

    public CoreMcConfiguration(Path workingDir) { this.workingDir = workingDir; }
    @Override
    public Path getWorkingDirectoryPath() { return workingDir; }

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

    @Override
    public void load() {
        int[] values = new int[18];
        if (PlatformSettings.reload(values) != values.length) {
            throw new IllegalStateException("No active WorldEdit configuration on this thread");
        }
        String locale = PlatformSettings.text(0);
        String[] keys = values[11] == 0 ? getDefaultDisallowedBlocks() : PlatformSettings.text(1).split(",");
        var banned = new HashSet<String>();
        for (String name : keys) banned.add(name.trim());
        setDefaultLocaleName(locale);
        disallowedBlocks = banned;
        defaultChangeLimit = values[0];
        maxChangeLimit = values[1];
        defaultVerticalHeight = values[2];
        defaultMaxPolygonalPoints = values[3];
        maxPolygonalPoints = values[4];
        defaultMaxPolyhedronPoints = values[5];
        maxPolyhedronPoints = values[6];
        calculationTimeout = values[7];
        maxCalculationTimeout = values[8];
        creativeEnable = values[9] != 0;
        cheatMode = values[10] != 0;
        wandItem = PlatformSettings.text(2);
        navigationWand = PlatformSettings.text(3);
        saveDir = PlatformSettings.text(4);
        scriptsDir = PlatformSettings.text(5);
        navigationWandMaxDistance = values[12];
        superPickaxeDrop = values[13] != 0;
        maxRadius = values[14];
        maxBrushRadius = values[15];
        LocalSession.MAX_HISTORY_SIZE = values[16];
        serverSideCUI = values[17] != 0;
    }
}
