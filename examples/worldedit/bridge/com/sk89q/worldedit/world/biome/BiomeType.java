// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.biome;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.function.pattern.BiomePattern;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.registry.Keyed;
import com.sk89q.worldedit.registry.NamespacedRegistry;
import com.sk89q.worldedit.util.formatting.text.Component;

public record BiomeType(String id) implements Keyed, BiomePattern {
    public static final NamespacedRegistry<BiomeType> REGISTRY =
        new NamespacedRegistry<>("biome type", "biome_type", "minecraft", true);

    @Override
    public BiomeType applyBiome(BlockVector3 position) { return this; }

    @Override
    public String toString() { return id; }

    public Component getRichName() {
        return WorldEdit.getInstance().getPlatformManager().queryCapability(Capability.GAME_HOOKS)
            .getRegistries().getBiomeRegistry().getRichName(this);
    }
}
