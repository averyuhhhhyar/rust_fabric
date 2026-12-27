// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.registry;

/** Registry providers supplied by one platform. */
public interface Registries {
    BlockRegistry getBlockRegistry();
    ItemRegistry getItemRegistry();
    EntityRegistry getEntityRegistry();
    BiomeRegistry getBiomeRegistry();
    BlockCategoryRegistry getBlockCategoryRegistry();
    ItemCategoryRegistry getItemCategoryRegistry();
}
