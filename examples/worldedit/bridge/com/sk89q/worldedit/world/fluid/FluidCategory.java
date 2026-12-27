// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.fluid;

import java.util.Set;
import com.sk89q.worldedit.registry.Category;
import com.sk89q.worldedit.registry.Keyed;
import com.sk89q.worldedit.registry.NamespacedRegistry;

public class FluidCategory extends Category<FluidType> implements Keyed {
    public static final NamespacedRegistry<FluidCategory> REGISTRY =
        new NamespacedRegistry<>("fluid tag", "fluid_tag", "minecraft");

    public FluidCategory(String id) { super(id, Set::of); }
}
