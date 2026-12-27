// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.google.gson.JsonParser;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.util.PropertiesConfiguration;
import dev.rustfabric.worldedit.ConfigurationFields;
import dev.rustfabric.worldedit.PlatformSettings;
import java.nio.file.Path;
import java.util.HashSet;

/** Numeric limits and permission flags from the same bounded Rust parser as the commands. */
public final class CoreMcConfiguration extends PropertiesConfiguration {
    public boolean creativeEnable;
    public boolean cheatMode;
    private final Path workingDir;

    private final boolean managed;

    public CoreMcConfiguration(Path workingDir) { this(workingDir, false); }

    CoreMcConfiguration(Path workingDir, boolean managed) {
        super(workingDir.resolve("worldedit.properties"));
        this.workingDir = workingDir;
        this.managed = managed;
    }

    @Override
    public Path getWorkingDirectoryPath() { return workingDir; }

    @Override
    public void load() {
        if (!managed) {
            super.load();
            return;
        }
        int[] values = new int[23];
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
        butcherDefaultRadius = values[18];
        butcherMaxRadius = values[19];
        maxSuperPickaxeSize = values[20];
        superPickaxeManyDrop = values[21] != 0;
        navigationUseGlass = values[22] != 0;
        properties.clear();
        JsonParser.parseString(PlatformSettings.text(6)).getAsJsonObject().entrySet()
            .forEach(e -> properties.setProperty(e.getKey(), e.getValue().getAsString()));
        ConfigurationFields.apply(this, this::getString, this::getInt, this::getBool);
    }

    @Override protected void loadExtra() {
        creativeEnable = getBool("use-in-creative", false);
        cheatMode = getBool("cheat-mode", false);
    }
}
