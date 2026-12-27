// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.weather;

public final class WeatherTypes {
    public static final WeatherType CLEAR = register(new WeatherType("clear"));
    public static final WeatherType RAIN = register(new WeatherType("rain"));
    public static final WeatherType THUNDER_STORM = register(new WeatherType("thunder_storm"));

    private WeatherTypes() {}

    public static WeatherType register(WeatherType value) {
        return WeatherType.REGISTRY.register(value.id(), value);
    }

    public static WeatherType get(String id) { return WeatherType.REGISTRY.get(id); }
}
