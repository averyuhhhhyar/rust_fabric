// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.generation;

import com.sk89q.worldedit.registry.Keyed;
import com.sk89q.worldedit.registry.NamespacedRegistry;

public record StructureType(String id) implements Keyed {
    public static final NamespacedRegistry<StructureType> REGISTRY =
        new NamespacedRegistry<>("structure type", "structure_type", "minecraft");

    @Override
    public String toString() { return id; }
}
