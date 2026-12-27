// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.fluid;

public final class FluidCategories {
    public static final FluidCategory LAVA = register(new FluidCategory("minecraft:lava"));
    public static final FluidCategory WATER = register(new FluidCategory("minecraft:water"));

    private FluidCategories() {}

    public static FluidCategory register(FluidCategory value) {
        return FluidCategory.REGISTRY.register(value.id(), value);
    }

    public static FluidCategory get(String id) { return FluidCategory.REGISTRY.get(id); }
}
