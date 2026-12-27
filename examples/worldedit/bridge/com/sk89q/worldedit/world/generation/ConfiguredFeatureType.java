// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.generation;

import com.sk89q.worldedit.registry.Keyed;
import com.sk89q.worldedit.registry.NamespacedRegistry;

public record ConfiguredFeatureType(String id) implements Keyed {
    public static final NamespacedRegistry<ConfiguredFeatureType> REGISTRY =
        new NamespacedRegistry<>("configured feature type", "configured_feature_type", "minecraft");

    @Override
    public String toString() { return id; }
}
