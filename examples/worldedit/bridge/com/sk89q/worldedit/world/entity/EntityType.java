// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.entity;

import com.sk89q.worldedit.registry.Keyed;
import com.sk89q.worldedit.registry.NamespacedRegistry;

public record EntityType(String id) implements Keyed {
    public static final NamespacedRegistry<EntityType> REGISTRY =
        new NamespacedRegistry<>("entity type", "entity_type", "minecraft", true);

    public EntityType {
        if (!id.contains(":")) id = "minecraft:" + id;
    }

    public String getName() { return id; }

    @Override
    public String toString() { return id; }
}
