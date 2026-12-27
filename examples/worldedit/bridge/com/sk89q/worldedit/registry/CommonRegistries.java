// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.registry;

import com.sk89q.worldedit.world.gamemode.GameModes;
import com.sk89q.worldedit.world.generation.WorldEditTreeTypes;
import com.sk89q.worldedit.world.weather.WeatherTypes;

/** Initialize the common keys without accessing platform data or enumerating block states. */
public final class CommonRegistries {
    private CommonRegistries() {}

    public static void init() {
        WorldEditTreeTypes.init();
        // Trigger each class's registration once. A plugin may have replaced or cleared entries since.
        GameModes.get("");
        WeatherTypes.get("");
        Registries.get("");
    }
}
