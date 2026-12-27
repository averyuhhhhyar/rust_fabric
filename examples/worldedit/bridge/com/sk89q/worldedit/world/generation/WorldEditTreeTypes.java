// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.generation;


public final class WorldEditTreeTypes {
    public static final TreeType RANDOM = new TreeType("worldedit:random");
    public static final TreeType PINE = new TreeType("worldedit:pine");

    private WorldEditTreeTypes() {}

    public static void init() {
        addIfAbsent(RANDOM);
        addIfAbsent(PINE);
    }

    private static void addIfAbsent(TreeType tree) {
        if (TreeType.REGISTRY.get(tree.id()) == null) {
            TreeType.REGISTRY.register(tree.id(), tree);
        }
    }
}
