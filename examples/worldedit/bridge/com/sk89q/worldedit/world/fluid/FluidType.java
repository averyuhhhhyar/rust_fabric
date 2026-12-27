// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.fluid;

import com.sk89q.worldedit.registry.Keyed;
import com.sk89q.worldedit.registry.NamespacedRegistry;

public record FluidType(String id) implements Keyed {
    public static final NamespacedRegistry<FluidType> REGISTRY =
        new NamespacedRegistry<>("fluid type", "fluid_type", "minecraft");

    @Override
    public String toString() { return id; }
}
