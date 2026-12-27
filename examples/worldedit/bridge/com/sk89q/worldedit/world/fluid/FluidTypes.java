// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.fluid;

public final class FluidTypes {
    public static final FluidType EMPTY = register(new FluidType("minecraft:empty"));
    public static final FluidType FLOWING_LAVA = register(new FluidType("minecraft:flowing_lava"));
    public static final FluidType FLOWING_WATER = register(new FluidType("minecraft:flowing_water"));
    public static final FluidType LAVA = register(new FluidType("minecraft:lava"));
    public static final FluidType WATER = register(new FluidType("minecraft:water"));

    private FluidTypes() {}

    public static FluidType register(FluidType value) {
        return FluidType.REGISTRY.register(value.id(), value);
    }

    public static FluidType get(String id) { return FluidType.REGISTRY.get(id); }
}
