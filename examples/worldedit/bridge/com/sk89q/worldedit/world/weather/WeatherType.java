// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.weather;

import com.sk89q.worldedit.registry.Keyed;
import com.sk89q.worldedit.registry.Registry;

public record WeatherType(String id) implements Keyed {
    public static final Registry<WeatherType> REGISTRY = new Registry<>("weather type", "weather_type");

    public String getName() { return id; }
    @Override public String toString() { return id; }
}
