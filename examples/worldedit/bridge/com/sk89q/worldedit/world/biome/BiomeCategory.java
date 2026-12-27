// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.biome;

import java.util.Set;
import java.util.function.Supplier;
import com.sk89q.worldedit.registry.Category;
import com.sk89q.worldedit.registry.Keyed;
import com.sk89q.worldedit.registry.NamespacedRegistry;

public class BiomeCategory extends Category<BiomeType> implements Keyed {
    public static final NamespacedRegistry<BiomeCategory> REGISTRY =
        new NamespacedRegistry<>("biome tag", "biome_tag", "minecraft", true);

    public BiomeCategory(String id) { super(id, Set::of); }

    public BiomeCategory(String id, Supplier<Set<BiomeType>> source) { super(id, source); }
}
